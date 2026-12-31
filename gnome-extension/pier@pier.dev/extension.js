// Ponte entre o GNOME Shell e o Pier.
//
// No Wayland um app comum não enxerga as janelas dos outros, não consegue focá-las e não reserva
// espaço na tela. Esta extensão roda dentro do Shell e expõe isso no session bus como
// `dev.pier.Shell`. Só o processo dono de `dev.pier.App` (o Pier) pode chamar os
// métodos; quando ele some (inclusive num crash), tudo o que foi alterado é desfeito.

import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Clutter from 'gi://Clutter';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import {ExtensionState} from 'resource:///org/gnome/shell/misc/extensionUtils.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const VERSION = 7;
const APP_NAME = 'dev.pier.App';
const BUS_NAME = 'dev.pier.Shell';
const OBJECT_PATH = '/dev/pier/Shell';
// Docks de outras extensões, que ficariam por cima da do Pier.
const DOCK_EXTENSIONS = [
    'dash-to-dock@micxgx.gmail.com',
    'ubuntu-dock@ubuntu.com',
    'dash2dock-lite@icedman.github.com',
    'dash2dock-animated@icedman.github.com',
];

const BLUR_RADIUS = 24;

const IFACE = `
<node>
  <interface name="dev.pier.Shell">
    <method name="ListWindows"><arg type="s" direction="out" name="json"/></method>
    <method name="Activate"><arg type="t" direction="in" name="id"/></method>
    <method name="Minimize"><arg type="t" direction="in" name="id"/></method>
    <method name="Close"><arg type="t" direction="in" name="id"/></method>
    <method name="ShowApps"/>
    <method name="OpenQuickSettings"/>
    <method name="OpenCalendar"/>
    <method name="ToggleDesktop"/>
    <method name="SetHideNative"><arg type="b" direction="in" name="hide"/></method>
    <method name="SetReservedHeight"><arg type="u" direction="in" name="height"/></method>
    <method name="SetReserved"><arg type="s" direction="in" name="edge"/><arg type="u" direction="in" name="height"/></method>
    <method name="SetReservedAt"><arg type="s" direction="in" name="edge"/><arg type="u" direction="in" name="height"/><arg type="i" direction="in" name="x"/><arg type="i" direction="in" name="y"/></method>
    <method name="Pointer"><arg type="i" direction="out" name="x"/><arg type="i" direction="out" name="y"/></method>
    <method name="SetShortcutsEnabled"><arg type="b" direction="in" name="enabled"/></method>
    <method name="SetShortcuts"><arg type="a(ss)" direction="in" name="shortcuts"/><arg type="as" direction="out" name="refused"/></method>
    <method name="SupportsGlass"><arg type="b" direction="out" name="supported"/></method>
    <method name="SetGlass"><arg type="s" direction="in" name="json"/></method>
    <signal name="WindowsChanged"/>
    <signal name="ShortcutActivated"><arg type="u" name="index"/></signal>
    <signal name="ShortcutPressed"><arg type="s" name="action"/></signal>
    <property name="Version" type="u" access="read"/>
  </interface>
</node>`;

// The stage view being painted. `Shell.BlurEffect` reads the pixels beneath the actor from it;
// its rounded mask is applied in our own pipeline instead.
let paintedView = null;

const BLUR_WEIGHTS = [0.2504, 0.2061, 0.1147, 0.0431, 0.0110];

function blurBody(axis) {
    const first = axis === 'x' ? 'step_x' : 'step_y';
    const terms = [`texture2D(cogl_sampler0, uv) * ${BLUR_WEIGHTS[0].toFixed(4)}`];
    for (let i = 1; i <= 4; i++) {
        const offset = `vec2(${axis === 'x' ? `${first} * ${i}.0` : '0.0'}, ${axis === 'y' ? `${first} * ${i}.0` : '0.0'})`;
        terms.push(`(texture2D(cogl_sampler0, uv + ${offset}) + texture2D(cogl_sampler0, uv - ${offset})) * ${(BLUR_WEIGHTS[i] / 2).toFixed(4)}`);
    }
    return terms.join('\n    + ');
}

const HORIZONTAL_DECLARATIONS = `
uniform float step_x;
`;

const HORIZONTAL_CODE = `
vec2 uv = cogl_tex_coord_in[0].xy;
vec4 color = ${blurBody('x')};
cogl_color_out = color;
`;

const VERTICAL_DECLARATIONS = `
uniform float step_y;
uniform float corner_radius;
uniform float actor_width;
uniform float actor_height;

float rounded_box_distance(vec2 point, vec2 half_size, float radius) {
    vec2 q = abs(point) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}
`;

const VERTICAL_CODE = `
vec2 uv = cogl_tex_coord_in[0].xy;
vec4 color = ${blurBody('y')};
vec2 size = vec2(max(1.0, actor_width), max(1.0, actor_height));
float radius = min(corner_radius, min(size.x, size.y) * 0.5);
float distance = rounded_box_distance(uv * size - size * 0.5, size * 0.5, radius);
float coverage = clamp(0.5 - distance, 0.0, 1.0);
cogl_color_out = color * coverage;
`;

function supportsGlass() {
    try {
        return typeof Cogl.Snippet?.new === 'function'
            && typeof Cogl.Pipeline?.new === 'function'
            && typeof Cogl.Texture2D?.new_with_size === 'function'
            && typeof Cogl.Offscreen?.new_with_texture === 'function'
            && typeof Clutter.LayerNode?.new_to_framebuffer === 'function'
            && typeof Clutter.PipelineNode === 'function'
            && typeof Clutter.Effect === 'function'
            && typeof GObject?.registerClass === 'function';
    } catch (_e) {
        return false;
    }
}

function makePipeline(context, texture, declarations, code) {
    const pipeline = Cogl.Pipeline.new(context);
    pipeline.set_layer_texture(0, texture);
    pipeline.set_layer_filters(0, Cogl.PipelineFilter.LINEAR, Cogl.PipelineFilter.LINEAR);
    pipeline.set_layer_wrap_mode(0, Cogl.PipelineWrapMode.CLAMP_TO_EDGE);
    const snippet = Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, declarations, null);
    snippet.set_replace(code);
    pipeline.add_snippet(snippet);
    return pipeline;
}

const GlassBlurEffect = supportsGlass() ? GObject.registerClass({
    GTypeName: 'PierGlassBlurEffect',
}, class GlassBlurEffect extends Clutter.Effect {
    _init(radius) {
        super._init();
        this.cornerRadius = radius;
        this.target = null;
    }

    setGeometry(width, height, radius) {
        if (this.cornerRadius === radius
            && (!this.target || (this.target.width === width && this.target.height === height)))
            return;
        this.cornerRadius = radius;
        if (this.target) {
            this.target.cornerRadius = radius;
            this.target.actorWidth = width;
            this.target.actorHeight = height;
            this.updateUniforms();
        }
        this.queue_repaint();
    }

    updateUniforms() {
        const target = this.target;
        if (!target)
            return;
        const scale = target.scale;
        const blur = Math.max(1, BLUR_RADIUS * scale);
        const step = blur / 4.0;
        const set = (pipeline, name, value) => {
            const location = pipeline.get_uniform_location(name);
            if (location >= 0)
                pipeline.set_uniform_1f(location, value);
        };
        set(target.horizontal, 'step_x', step / target.texWidth);
        set(target.vertical, 'step_y', step / target.texHeight);
        set(target.vertical, 'corner_radius', target.cornerRadius);
        set(target.vertical, 'actor_width', target.actorWidth);
        set(target.vertical, 'actor_height', target.actorHeight);
    }

    releaseTargets() {
        this.target = null;
    }

    ensureTarget(context, width, height, scale, radius) {
        const texWidth = Math.max(1, Math.ceil(width * scale));
        const texHeight = Math.max(1, Math.ceil(height * scale));
        const current = this.target;
        if (current
            && current.context === context
            && current.width === width
            && current.height === height
            && current.texWidth === texWidth
            && current.texHeight === texHeight
            && current.scale === scale)
            return current;

        const makeTarget = (textureWidth, textureHeight) => {
            const texture = Cogl.Texture2D.new_with_size(context, textureWidth, textureHeight);
            texture.set_components(Cogl.TextureComponents.RGBA);
            texture.allocate();
            const framebuffer = Cogl.Offscreen.new_with_texture(texture);
            framebuffer.allocate();
            return {texture, framebuffer};
        };
        const capture = makeTarget(texWidth, texHeight);
        const intermediate = makeTarget(texWidth, texHeight);
        intermediate.framebuffer.set_viewport(0, 0, texWidth, texHeight);
        intermediate.framebuffer.orthographic(0, 0, width, height, -1, 1);

        const layerPipeline = Cogl.Pipeline.new(context);
        layerPipeline.set_layer_texture(0, intermediate.texture);
        const horizontal = makePipeline(context, capture.texture, HORIZONTAL_DECLARATIONS, HORIZONTAL_CODE);
        const vertical = makePipeline(context, intermediate.texture, VERTICAL_DECLARATIONS, VERTICAL_CODE);

        this.target = {
            context, width, height, scale, radius, cornerRadius: radius, texWidth, texHeight,
            capture, intermediate, layerPipeline, horizontal, vertical,
            actorWidth: width, actorHeight: height,
        };
        this.updateUniforms();
        return this.target;
    }

    vfunc_paint_node(node, paintContext, _flags) {
        try {
            this.paintGlass(node, paintContext);
        } catch (e) {
            if (!this.failed) {
                this.failed = true;
                console.error(`Pier: falha ao desenhar o vidro: ${e}\n${e.stack ?? ''}`);
            }
            this.releaseTargets();
        }
    }

    paintGlass(node, paintContext) {
        const actor = this.get_actor();
        const view = paintedView;
        if (!actor || !view || actor.width <= 0 || actor.height <= 0)
            return;
        const framebuffer = paintContext?.get_framebuffer
            ? paintContext.get_framebuffer()
            : view.get_framebuffer();
        if (!framebuffer)
            return;
        const layout = view.layout ?? view.get_layout();
        const scale = view.get_scale();
        if (!layout)
            return;

        const target = this.ensureTarget(
            framebuffer.get_context(),
            actor.width,
            actor.height,
            scale,
            this.cornerRadius);
        if (!target)
            return;
        const blit = Cogl.Framebuffer.prototype?.blit
            ? (source, ...args) => source.blit(...args)
            : Cogl.blit_framebuffer;

        const [stageX, stageY] = actor.get_transformed_position();
        const sourceX = Math.round((stageX - layout.x) * scale);
        const sourceY = Math.round((stageY - layout.y) * scale);
        if (sourceX < 0 || sourceY < 0)
            return;
        blit(framebuffer, target.capture.framebuffer,
            sourceX, sourceY, 0, 0, target.texWidth, target.texHeight);

        // Horizontal pass into the intermediate framebuffer, then the vertical pass with the
        // rounded-rectangle mask to the stage.
        const pass = Clutter.LayerNode.new_to_framebuffer(
            target.intermediate.framebuffer,
            target.layerPipeline);
        pass.set_name('PierGlass horizontal');
        node.add_child(pass);
        const passNode = new Clutter.PipelineNode(target.horizontal);
        passNode.set_name('PierGlass horizontal sample');
        const box = new Clutter.ActorBox();
        box.init(0, 0, actor.width, actor.height);
        passNode.add_rectangle(box);
        pass.add_child(passNode);

        const output = new Clutter.PipelineNode(target.vertical);
        output.set_name('PierGlass output');
        output.add_rectangle(box);
        node.add_child(output);
    }
}) : null;

class PierService {
    constructor() {
        this._appOwner = null;
        this._windowSignals = new Map();
        this._displaySignals = [];
        this._otherSignals = [];
        this._stageSignals = [];
        this._changedSource = 0;
        this._reserve = null;
        this._reservedHeight = 0;
        this._reservedEdge = 'bottom';
        this._reservedAt = null;
        this._hiddenNative = null;
        this._accelerators = new Map();
        this._acceleratorSignal = 0;
        this._desktopWindows = new Set();
        this._glassSupported = supportsGlass();
        this._glassGroup = null;
        this._glassItems = new Map();
    }

    enable() {
        this._glassSupported = supportsGlass();
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._dbus.export(Gio.DBus.session, OBJECT_PATH);
        this._ownId = Gio.bus_own_name(Gio.BusType.SESSION, BUS_NAME, Gio.BusNameOwnerFlags.NONE, null, null, null);
        this._watchId = Gio.bus_watch_name(
            Gio.BusType.SESSION,
            APP_NAME,
            Gio.BusNameWatcherFlags.NONE,
            (_conn, _name, owner) => {
                this._appOwner = owner;
            },
            () => {
                this._appOwner = null;
                this._reset();
            }
        );
        this._stageSignals = [
            [global.stage, global.stage.connect('before-paint', (_stage, view) => {
                paintedView = view;
            })],
            [global.stage, global.stage.connect('after-paint', () => {
                paintedView = null;
            })],
        ];

        const display = global.display;
        this._displaySignals = [
            display.connect('window-created', (_d, win) => {
                this._trackWindow(win);
                this._changed();
            }),
            display.connect('notify::focus-window', () => this._changed()),
            display.connect('in-fullscreen-changed', () => this._changed()),
        ];
        this._otherSignals = [
            [Main.overview, Main.overview.connect('showing', () => this._changed())],
            [Main.overview, Main.overview.connect('hidden', () => this._changed())],
            [Shell.WindowTracker.get_default(), Shell.WindowTracker.get_default().connect('tracked-windows-changed', () => this._changed())],
            [Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => {
                this._placeReserve();
                this._resizeGlassGroup();
            })],
        ];
        for (const actor of global.get_window_actors())
            this._trackWindow(actor.meta_window);
    }

    disable() {
        this._reset();
        if (this._changedSource)
            GLib.source_remove(this._changedSource);
        this._changedSource = 0;
        for (const id of this._displaySignals)
            global.display.disconnect(id);
        this._displaySignals = [];
        for (const [obj, id] of this._otherSignals)
            obj.disconnect(id);
        this._otherSignals = [];
        for (const [obj, id] of this._stageSignals)
            obj.disconnect(id);
        this._stageSignals = [];
        paintedView = null;
        for (const [win, ids] of this._windowSignals)
            ids.forEach(id => win.disconnect(id));
        this._windowSignals.clear();
        Gio.bus_unwatch_name(this._watchId);
        Gio.bus_unown_name(this._ownId);
        this._dbus.unexport();
        this._dbus = null;
    }

    // ---- D-Bus: só o Pier pode chamar ----

    _guard(invocation) {
        if (this._appOwner && invocation.get_sender() === this._appOwner)
            return true;
        invocation.return_dbus_error('dev.pier.Shell.Error.AccessDenied', 'só o Pier pode usar esta interface');
        return false;
    }

    _handle(invocation, fn) {
        if (!this._guard(invocation))
            return;
        try {
            const result = fn();
            invocation.return_value(result ?? null);
        } catch (e) {
            invocation.return_dbus_error('dev.pier.Shell.Error.Failed', String(e));
        }
    }

    get Version() {
        return VERSION;
    }

    ListWindowsAsync(_params, invocation) {
        this._handle(invocation, () => new GLib.Variant('(s)', [JSON.stringify(this._snapshot())]));
    }

    ActivateAsync([id], invocation) {
        this._handle(invocation, () => {
            const win = this._find(id);
            if (win)
                Main.activateWindow(win, global.get_current_time());
        });
    }

    MinimizeAsync([id], invocation) {
        this._handle(invocation, () => this._find(id)?.minimize());
    }

    CloseAsync([id], invocation) {
        this._handle(invocation, () => this._find(id)?.delete(global.get_current_time()));
    }

    ShowAppsAsync(_params, invocation) {
        this._handle(invocation, () => {
            if (Main.overview.visible)
                Main.overview.hide();
            else
                Main.overview.showApps();
        });
    }

    OpenQuickSettingsAsync(_params, invocation) {
        this._handle(invocation, () => Main.panel.statusArea.quickSettings?.menu.toggle());
    }

    OpenCalendarAsync(_params, invocation) {
        this._handle(invocation, () => Main.panel.statusArea.dateMenu?.menu.toggle());
    }

    ToggleDesktopAsync(_params, invocation) {
        this._handle(invocation, () => this._toggleDesktop());
    }

    SetHideNativeAsync([hide], invocation) {
        this._handle(invocation, () => this._setHideNative(hide));
    }

    SetReservedHeightAsync([height], invocation) {
        this._handle(invocation, () => this._setReservedHeight(height));
    }

    SetReservedAsync([edge, height], invocation) {
        this._handle(invocation, () => {
            this._reservedAt = null;
            this._setReserved(edge, height);
        });
    }

    SetReservedAtAsync([edge, height, x, y], invocation) {
        this._handle(invocation, () => {
            this._reservedAt = [x, y];
            this._setReserved(edge, height);
        });
    }

    PointerAsync(_params, invocation) {
        this._handle(invocation, () => {
            const [x, y] = global.get_pointer();
            return new GLib.Variant('(ii)', [x, y]);
        });
    }

    SetShortcutsEnabledAsync([enabled], invocation) {
        this._handle(invocation, () => this._setShortcutsEnabled(enabled));
    }

    SetShortcutsAsync([shortcuts], invocation) {
        this._handle(invocation, () => new GLib.Variant('(as)', [this._setShortcuts(shortcuts)]));
    }

    SupportsGlassAsync(_params, invocation) {
        this._handle(invocation, () => new GLib.Variant('(b)', [this._glassSupported]));
    }

    SetGlassAsync([json], invocation) {
        this._handle(invocation, () => this._syncGlass(JSON.parse(json)));
    }

    // ---- Vidro líquido atrás das janelas do Pier ----

    _findGlassSource(pid, title) {
        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            if (win && win.get_pid() === pid && win.get_title() === title)
                return actor;
        }
        return null;
    }

    _resizeGlassGroup() {
        if (!this._glassGroup)
            return;
        const [width, height] = global.stage.get_size();
        this._glassGroup.set_size(width, height);
    }

    _placeGlassItem(item) {
        const source = item.source;
        const entry = item.entry;
        if (!source || !entry)
            return;
        const [x, y] = source.get_position();
        item.actor.set_position(x + entry.x, y + entry.y);
        item.actor.set_size(entry.width, entry.height);
        item.actor.visible = !entry.hidden && source.visible;
    }

    _removeGlassItem(key) {
        const item = this._glassItems.get(key);
        if (!item)
            return;
        for (const [obj, id] of item.signalIds)
            obj.disconnect(id);
        item.signalIds = [];
        if (item.actor) {
            item.actor.destroy();
            item.actor = null;
        }
        this._glassItems.delete(key);
    }

    _clearGlass() {
        for (const key of [...this._glassItems.keys()])
            this._removeGlassItem(key);
        if (this._glassGroup) {
            this._glassGroup.destroy();
            this._glassGroup = null;
        }
    }

    _syncGlass(entries) {
        if (!this._glassSupported || !Array.isArray(entries))
            return;
        if (!this._glassGroup) {
            this._glassGroup = new St.Widget({name: 'pier-glass-group', reactive: false});
            this._glassGroup.set_position(0, 0);
            this._resizeGlassGroup();
            global.window_group.add_child(this._glassGroup);
        }
        this._resizeGlassGroup();

        const desired = new Set();
        let lowestSource = null;
        let lowestIndex = Infinity;
        const children = global.window_group.get_children();
        const indexOf = new Map(children.map((child, index) => [child, index]));

        for (const entry of entries) {
            if (!entry || typeof entry.id !== 'string'
                || !(entry.width > 0) || !(entry.height > 0))
                continue;
            const key = entry.id;
            desired.add(key);
            const source = this._findGlassSource(entry.pid, entry.window);
            if (!source) {
                this._removeGlassItem(key);
                continue;
            }
            const sourceIndex = indexOf.get(source) ?? Infinity;
            if (sourceIndex < lowestIndex) {
                lowestIndex = sourceIndex;
                lowestSource = source;
            }

            let item = this._glassItems.get(key);
            if (!item) {
                const effect = new GlassBlurEffect(entry.radius || 0);
                const actor = new St.Widget({name: `pier-glass-${key}`, reactive: false});
                actor.add_effect(effect);
                this._glassGroup.add_child(actor);
                item = {actor, effect, source: null, entry: null, signalIds: []};
                this._glassItems.set(key, item);
            }
            if (item.source !== source) {
                for (const [obj, id] of item.signalIds)
                    obj.disconnect(id);
                item.signalIds = [];
                const update = () => this._placeGlassItem(item);
                for (const signal of ['notify::x', 'notify::y', 'notify::width', 'notify::height', 'notify::visible']) {
                    try {
                        item.signalIds.push([source, source.connect(signal, update)]);
                    } catch (_e) {
                        // Some Clutter versions do not expose every property notification.
                    }
                }
                item.source = source;
            }
            item.entry = entry;
            item.effect.setGeometry(entry.width, entry.height, entry.radius || 0);
            this._placeGlassItem(item);
        }

        for (const key of [...this._glassItems.keys()]) {
            if (!desired.has(key))
                this._removeGlassItem(key);
        }
        if (lowestSource)
            global.window_group.set_child_below_sibling(this._glassGroup, lowestSource);
        else if (this._glassGroup.get_parent())
            global.window_group.set_child_above_sibling(this._glassGroup, null);
    }

    // ---- Janelas ----

    _trackWindow(win) {
        if (!win || this._windowSignals.has(win))
            return;
        const ids = [
            win.connect('notify::title', () => this._changed()),
            win.connect('notify::minimized', () => this._changed()),
            win.connect('notify::skip-taskbar', () => this._changed()),
            win.connect('unmanaged', () => {
                ids.forEach(id => win.disconnect(id));
                this._windowSignals.delete(win);
                this._desktopWindows.delete(win);
                this._changed();
            }),
        ];
        this._windowSignals.set(win, ids);
    }

    // Agrupa rajadas de eventos num único sinal.
    _changed() {
        if (this._changedSource)
            return;
        this._changedSource = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
            this._changedSource = 0;
            this._dbus?.emit_signal('WindowsChanged', null);
            return GLib.SOURCE_REMOVE;
        });
    }

    _find(id) {
        return global.display
            .get_tab_list(Meta.TabList.NORMAL_ALL, null)
            .find(w => String(w.get_id()) === String(id)) ?? null;
    }

    _snapshot() {
        const tracker = Shell.WindowTracker.get_default();
        // Ordem de uso mais recente primeiro, em todas as áreas de trabalho.
        const windows = global.display
            .get_tab_list(Meta.TabList.NORMAL_ALL, null)
            .filter(w => !w.is_skip_taskbar())
            .map(w => {
                const appId = tracker.get_window_app(w)?.get_id() ?? null;
                return {
                    id: w.get_id(),
                    title: w.get_title() ?? '',
                    appId: appId && !appId.startsWith('window:') ? appId : null,
                    wmClass: w.get_wm_class() ?? null,
                    pid: w.get_pid(),
                    minimized: w.minimized,
                };
            });
        const focus = global.display.focus_window;
        return {
            windows,
            focus: focus ? {id: focus.get_id(), pid: focus.get_pid(), fullscreen: focus.is_fullscreen()} : null,
            overview: Main.overview.visible,
            fullscreenMonitors: Main.overview.visible ? [] : Main.layoutManager.monitors
                .filter((_m, i) => global.display.get_monitor_in_fullscreen(i))
                .map(m => ({x: m.x, y: m.y, width: m.width, height: m.height})),
        };
    }

    // ---- Mostrar a área de trabalho ----

    // O Mutter tem esse modo internamente (`showing_desktop`), mas não o expõe para extensões:
    // as janelas minimizadas daqui ficam lembradas para o próximo toque devolvê-las.
    _toggleDesktop() {
        if (this._desktopWindows.size > 0) {
            this._restoreDesktop();
            return;
        }
        const workspace = global.workspace_manager.get_active_workspace();
        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            if (win.is_skip_taskbar() || win.minimized)
                continue;
            if (win.get_workspace() !== workspace && !win.is_on_all_workspaces())
                continue;
            this._desktopWindows.add(win);
            win.minimize();
        }
    }

    _restoreDesktop() {
        const windows = [...this._desktopWindows];
        this._desktopWindows.clear();
        for (const win of windows)
            win.unminimize();
    }

    // ---- Esconder o Dash e docks de outras extensões ----

    // As docks de outras extensões são suspensas chamando o disable()/enable() delas direto, sem
    // passar pelo gerenciador de extensões: nada vai para o gsettings, então um logout ou um
    // reinício do Shell no meio do caminho não as deixa desligadas.
    _setHideNative(hide) {
        if (hide && !this._hiddenNative) {
            const suspended = [];
            for (const uuid of DOCK_EXTENSIONS) {
                const ext = Main.extensionManager.lookup(uuid);
                if (ext?.state !== ExtensionState.ACTIVE || !ext.stateObj)
                    continue;
                try {
                    ext.stateObj.disable();
                    suspended.push(ext);
                } catch (e) {
                    console.error(`Pier: falha ao suspender ${uuid}: ${e}`);
                }
            }
            // Depois das extensões: o disable() delas costuma reexibir o Dash.
            const dash = Main.overview.dash;
            dash.hide();
            dash.set_height(0);
            this._hiddenNative = {dash, suspended};
        } else if (!hide && this._hiddenNative) {
            const {dash, suspended} = this._hiddenNative;
            this._hiddenNative = null;
            dash.set_height(-1);
            dash.show();
            for (const ext of suspended) {
                // O usuário pode ter desligado a extensão enquanto ela estava suspensa.
                if (ext.state !== ExtensionState.ACTIVE)
                    continue;
                try {
                    ext.stateObj.enable();
                } catch (e) {
                    console.error(`Pier: falha ao reativar ${ext.uuid}: ${e}`);
                }
            }
        }
    }

    // ---- Área reservada na borda da tela ----

    // A borda onde a dock vive ("bottom", "top", "left" ou "right") e a espessura reservada.
    _setReserved(edge, height) {
        if (['top', 'bottom', 'left', 'right'].includes(edge))
            this._reservedEdge = edge;
        this._setReservedHeight(height);
    }

    _setReservedHeight(height) {
        this._reservedHeight = height;
        if (height > 0 && !this._reserve) {
            // Ator invisível que só existe para o Mutter tirar esta faixa da área de trabalho.
            this._reserve = new St.Widget({name: 'pierReserve', reactive: false});
            Main.layoutManager.addChrome(this._reserve, {affectsStruts: true, affectsInputRegion: false, trackFullscreen: true});
        } else if (height === 0 && this._reserve) {
            Main.layoutManager.removeChrome(this._reserve);
            this._reserve.destroy();
            this._reserve = null;
        }
        this._placeReserve();
    }

    // O monitor da dock: o que contém o ponto mandado pelo Pier, ou o principal.
    _reserveMonitor() {
        const at = this._reservedAt;
        const monitor = at && Main.layoutManager.monitors.find(m =>
            at[0] >= m.x && at[0] < m.x + m.width && at[1] >= m.y && at[1] < m.y + m.height);
        return monitor ?? Main.layoutManager.primaryMonitor;
    }

    _placeReserve() {
        const monitor = this._reserveMonitor();
        if (!this._reserve || !monitor)
            return;
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const thickness = Math.round(this._reservedHeight * scale);
        const [x, y, width, height] = {
            top: [monitor.x, monitor.y, monitor.width, thickness],
            bottom: [monitor.x, monitor.y + monitor.height - thickness, monitor.width, thickness],
            left: [monitor.x, monitor.y, thickness, monitor.height],
            right: [monitor.x + monitor.width - thickness, monitor.y, thickness, monitor.height],
        }[this._reservedEdge];
        this._reserve.set_position(x, y);
        this._reserve.set_size(width, height);
    }

    // ---- Atalhos ----

    // Versões do Pier anteriores ao SetShortcuts: só os Ctrl+Alt+1..9, avisados pela posição.
    _setShortcutsEnabled(enabled) {
        this._releaseShortcuts();
        if (!enabled)
            return;
        for (let i = 0; i < 9; i++)
            this._grab(`<Control><Alt>${i + 1}`, 'ShortcutActivated', new GLib.Variant('(u)', [i]));
    }

    // Troca a lista inteira de [ação, acelerador] e devolve as ações que o Shell recusou.
    _setShortcuts(shortcuts) {
        this._releaseShortcuts();
        return shortcuts
            .filter(([id, accelerator]) => !this._grab(accelerator, 'ShortcutPressed', new GLib.Variant('(s)', [id])))
            .map(([id]) => id);
    }

    _grab(accelerator, signal, args) {
        const action = global.display.grab_accelerator(accelerator, Meta.KeyBindingFlags.NONE);
        if (action === Meta.KeyBindingAction.NONE)
            return false;
        Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW);
        this._accelerators.set(action, [signal, args]);
        this._acceleratorSignal ||= global.display.connect('accelerator-activated', (_d, activated) => {
            const emit = this._accelerators.get(activated);
            if (emit)
                this._dbus?.emit_signal(...emit);
        });
        return true;
    }

    _releaseShortcuts() {
        for (const action of this._accelerators.keys()) {
            global.display.ungrab_accelerator(action);
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NONE);
        }
        this._accelerators.clear();
        if (this._acceleratorSignal)
            global.display.disconnect(this._acceleratorSignal);
        this._acceleratorSignal = 0;
    }

    _reset() {
        // Sem o Pier por perto ninguém chamaria o toque de volta: as janelas voltam agora.
        this._restoreDesktop();
        this._setHideNative(false);
        this._setReserved('bottom', 0);
        this._releaseShortcuts();
        this._clearGlass();
    }
}

export default class PierExtension extends Extension {
    enable() {
        this._service = new PierService();
        this._service.enable();
    }

    disable() {
        this._service?.disable();
        this._service = null;
    }
}
