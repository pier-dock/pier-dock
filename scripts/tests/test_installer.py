"""Installer integration tests; never use the real home directory or network."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

INSTALLER = Path(__file__).resolve().parents[1] / "install.sh"


class InstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        # Exercise both shell quoting and Desktop Entry escaping.
        self.home = self.root / "home space's $cash `tick` %mark \\slash \"quote\""
        self.home.mkdir()
        self.commands = self.root / "commands"
        self.commands.mkdir()
        self.env = dict(os.environ, HOME=str(self.home),
                        XDG_DATA_HOME=str(self.home / "data"),
                        XDG_BIN_HOME=str(self.home / "bin"),
                        XDG_CONFIG_HOME=str(self.home / ".config"),
                        PATH=f"{self.commands}:{os.environ['PATH']}")
        self.image = self.root / "download.AppImage"
        self.image.write_text('#!/bin/sh\nprintf "%s\\n" "$APPIMAGE_EXTRACT_AND_RUN" "$@"\n')
        self.command("uname", '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo x86_64;; esac\n')
        self.command("curl", '''#!/bin/sh
while [ "$1" != --output ]; do shift; done
case "$3" in *.sha256) cp "$MOCK_CHECKSUM" "$2";; *) cp "$MOCK_IMAGE" "$2";; esac
''')
        self.checksum = self.root / "checksum"
        self.checksum.write_text(hashlib.sha256(self.image.read_bytes()).hexdigest() + "  release.AppImage\n")
        self.env.update(MOCK_IMAGE=str(self.image), MOCK_CHECKSUM=str(self.checksum))

    def command(self, name, content):
        path = self.commands / name
        path.write_text(content)
        path.chmod(0o755)

    def run_installer(self, *args, succeeds=True):
        result = subprocess.run(["sh", str(INSTALLER), *map(str, args)],
                                env=self.env, capture_output=True, text=True)
        if succeeds:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
        return result

    @property
    def app(self):
        return Path(self.env["XDG_DATA_HOME"]) / "pier"

    def assert_launches(self):
        launcher = Path(self.env["XDG_BIN_HOME"]) / "pier"
        result = subprocess.run([str(launcher), "a b", "$literal", "--test"],
                                env=self.env, capture_output=True, text=True, check=True)
        self.assertEqual(result.stdout.splitlines(), ["1", "a b", "$literal", "--test"])
        entry = Path(self.env["XDG_DATA_HOME"]) / "applications/pier.desktop"
        if shutil.which("desktop-file-validate"):
            subprocess.run(["desktop-file-validate", str(entry)], check=True)
        # GLib parses both Desktop Entry and Exec escaping exactly as a launcher does.
        if shutil.which("gio"):
            result = subprocess.run(["gio", "launch", str(entry)], env=self.env,
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("1\n", result.stdout)

    def test_offline_install_and_launch(self):
        self.run_installer("--appimage", self.image)
        self.assert_launches()
        self.assertEqual(self.image.stat().st_mode & 0o111, 0)

    def test_download_and_launch(self):
        self.run_installer()
        self.assert_launches()

    def test_streamed_install_and_uninstall(self):
        # subprocess input is delivered through a pipe, as in curl | sh.
        script = INSTALLER.read_text()
        result = subprocess.run(["sh"], input=script, env=self.env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_launches()
        result = subprocess.run(["sh", "-s", "--", "--uninstall"], input=script,
                                env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.app / "Pier.AppImage").exists())

    def test_truncated_stream_does_not_start_installation(self):
        script = INSTALLER.read_text()
        # Even a complete function definition must not execute until the final call.
        truncated = script.rsplit('main "$@"', 1)[0]
        result = subprocess.run(["sh"], input=truncated, env=self.env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.app.exists())
        # Also exercise an interruption inside the function body.
        truncated = script[:script.index('mv -f "$stage/Pier.AppImage"')]
        result = subprocess.run(["sh"], input=truncated, env=self.env,
                                capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.app.exists())

    def test_bad_checksum_preserves_existing_installation(self):
        self.run_installer("--appimage", self.image)
        old = (self.app / "Pier.AppImage").read_bytes()
        self.image.write_text("replacement")
        result = self.run_installer(succeeds=False)
        self.assertIn("Checksum mismatch", result.stderr)
        self.assertEqual((self.app / "Pier.AppImage").read_bytes(), old)
        self.assertEqual(list(self.app.glob(".install.*")), [])

    def test_reinstall_and_uninstall_keep_settings_and_unknown_files(self):
        self.run_installer("--appimage", self.image)
        self.run_installer("--appimage", self.image)
        settings = self.home / ".config/pier/config.json"
        settings.parent.mkdir(parents=True)
        settings.write_text('{}')
        unknown = self.app / "personal-file"
        unknown.write_text("keep")
        self.run_installer("--uninstall")
        self.assertTrue(settings.exists())
        self.assertTrue(unknown.exists())
        self.assertFalse((self.app / "Pier.AppImage").exists())
        self.assertFalse((self.home / "data/applications/pier.desktop").exists())
        self.assertFalse((self.home / "bin/pier").is_symlink())

    def test_uninstall_removes_own_autostart_only(self):
        self.run_installer("--appimage", self.image)
        autostart = self.home / ".config/autostart/pier.desktop"
        autostart.parent.mkdir(parents=True)
        autostart.write_text(f"[Desktop Entry]\nExec={self.app}/Pier.AppImage --appimage-extract-and-run\n")
        self.run_installer("--uninstall")
        self.assertFalse(autostart.exists())
        self.run_installer("--appimage", self.image)
        autostart.write_text("[Desktop Entry]\nExec=/some/other/Pier.AppImage\n")
        self.run_installer("--uninstall")
        self.assertTrue(autostart.exists())

    def test_uninstall_preserves_replaced_command(self):
        self.run_installer("--appimage", self.image)
        launcher = self.home / "bin/pier"
        launcher.unlink()
        launcher.write_text("user command")
        self.run_installer("--uninstall")
        self.assertEqual(launcher.read_text(), "user command")

    def test_conflicting_command_is_preserved(self):
        command = self.home / "bin/pier"
        command.parent.mkdir()
        command.write_text("existing")
        self.run_installer("--appimage", self.image, succeeds=False)
        self.assertEqual(command.read_text(), "existing")
        self.assertFalse((self.app / "Pier.AppImage").exists())

    def test_failed_download_and_empty_image(self):
        self.command("curl", "#!/bin/sh\nexit 22\n")
        self.run_installer(succeeds=False)
        self.assertFalse((self.app / "Pier.AppImage").exists())
        self.image.write_text("")
        self.run_installer("--appimage", self.image, succeeds=False)

    def test_unsupported_platform_and_architecture(self):
        self.command("uname", "#!/bin/sh\necho Darwin\n")
        self.run_installer(succeeds=False)
        self.command("uname", '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo aarch64;; esac\n')
        self.run_installer(succeeds=False)
        self.assertFalse(self.app.exists())

    def test_invalid_arguments_and_relative_xdg_directory(self):
        for args in [("--appimage",), ("--bad",), ("--uninstall", "--appimage", self.image)]:
            self.run_installer(*args, succeeds=False)
        self.env["XDG_DATA_HOME"] = "relative"
        self.run_installer("--appimage", self.image, succeeds=False)

    def test_default_xdg_directories(self):
        del self.env["XDG_DATA_HOME"]
        del self.env["XDG_BIN_HOME"]
        self.run_installer("--appimage", self.image)
        self.assertTrue((self.home / ".local/share/pier/Pier.AppImage").exists())
        self.assertTrue((self.home / ".local/bin/pier").is_symlink())


if __name__ == "__main__":
    unittest.main()
