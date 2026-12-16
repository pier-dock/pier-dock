/** Limita as strings de imagens retidas; imagens já na tela continuam válidas após a expulsão. */
export class ImageCache {
  private entries = new Map<string, { promise: Promise<string | null>; bytes: number }>();
  private bytes = 0;
  private maxEntries: number;
  private maxBytes: number;

  constructor(maxEntries: number, maxBytes: number) {
    this.maxEntries = maxEntries;
    this.maxBytes = maxBytes;
  }

  load(key: string, read: () => Promise<string | null>): Promise<string | null> {
    const hit = this.entries.get(key);
    if (hit) {
      this.entries.delete(key);
      this.entries.set(key, hit);
      return hit.promise;
    }
    const entry = { promise: Promise.resolve<string | null>(null), bytes: 0 };
    entry.promise = Promise.resolve().then(read).then(
      (value) => {
        // Uma leitura antiga pode terminar depois de sua entrada ter sido expulsa/substituída.
        if (this.entries.get(key) === entry) {
          if (value === null) this.remove(key);
          else {
            entry.bytes = value.length * 2;
            this.bytes += entry.bytes;
            this.trim();
          }
        }
        return value;
      },
      (error) => {
        if (this.entries.get(key) === entry) this.remove(key);
        throw error;
      },
    );
    this.entries.set(key, entry);
    this.trim();
    return entry.promise;
  }

  private remove(key: string) {
    const entry = this.entries.get(key);
    if (!entry) return;
    this.bytes -= entry.bytes;
    this.entries.delete(key);
  }

  private trim() {
    while (this.entries.size > this.maxEntries || this.bytes > this.maxBytes) {
      this.remove(this.entries.keys().next().value!);
    }
  }
}
