/**
 * Runtime platform helpers so the same build runs as a web app and inside the
 * Tauri desktop shell ("Dhorix Prints").
 *
 * - Web: files are saved with a regular `<a download>` link.
 * - Desktop: files are saved through the native "Save as" dialog
 *   (Tauri dialog + fs plugins). The plugins are imported lazily, so the web
 *   bundle never loads them.
 */

export const APP_NAME = 'Dhorix Prints';

/** True when running inside the Tauri desktop webview. */
export function isDesktop(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function browserDownload(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  // Give the browser a moment to start the download before revoking.
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function extensionOf(filename: string): string | null {
  const m = /\.([a-z0-9]+)$/i.exec(filename);
  return m ? m[1].toLowerCase() : null;
}

async function desktopSave(blob: Blob, filename: string): Promise<boolean> {
  const [{ save }, { writeFile }] = await Promise.all([
    import('@tauri-apps/plugin-dialog'),
    import('@tauri-apps/plugin-fs'),
  ]);
  const ext = extensionOf(filename);
  const path = await save({
    defaultPath: filename,
    filters: ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : undefined,
  });
  if (!path) return false; // user cancelled
  const bytes = new Uint8Array(await blob.arrayBuffer());
  await writeFile(path, bytes);
  return true;
}

/**
 * Save a file to the user's machine. Resolves `true` when written (web:
 * download started), `false` when the user cancelled the desktop dialog.
 */
export async function saveFile(data: Blob | Uint8Array | string, filename: string, mime = 'application/octet-stream'): Promise<boolean> {
  let blob: Blob;
  if (data instanceof Blob) {
    blob = data;
  } else if (typeof data === 'string') {
    blob = new Blob([data], { type: mime });
  } else {
    const copy = new Uint8Array(data.byteLength);
    copy.set(data);
    blob = new Blob([copy], { type: mime });
  }
  if (isDesktop()) {
    try {
      return await desktopSave(blob, filename);
    } catch (err) {
      console.error('Native save failed, falling back to download', err);
    }
  }
  browserDownload(blob, filename);
  return true;
}

/** Save a `data:` URL (e.g. canvas PNG) as a file. */
export async function saveDataUrl(dataUrl: string, filename: string): Promise<boolean> {
  const res = await fetch(dataUrl);
  return saveFile(await res.blob(), filename);
}

export interface NamedFile {
  name: string;
  blob: Blob;
}

const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

/**
 * Save several files at once.
 * - Desktop: pick a folder once, every file is written into it.
 * - Web: one download per file (the browser may ask to allow multiple downloads).
 * Resolves the number of files written (0 when the folder picker was cancelled).
 */
export async function saveFiles(files: NamedFile[]): Promise<number> {
  if (files.length === 0) return 0;
  if (isDesktop()) {
    try {
      const [{ open }, { writeFile }, { join }] = await Promise.all([
        import('@tauri-apps/plugin-dialog'),
        import('@tauri-apps/plugin-fs'),
        import('@tauri-apps/api/path'),
      ]);
      const dir = await open({ directory: true, multiple: false, title: `Choose a folder for ${files.length} file(s)` });
      if (!dir || Array.isArray(dir)) return 0;
      for (const f of files) {
        await writeFile(await join(dir, f.name), new Uint8Array(await f.blob.arrayBuffer()));
      }
      return files.length;
    } catch (err) {
      console.error('Native folder save failed, falling back to downloads', err);
    }
  }
  for (const f of files) {
    browserDownload(f.blob, f.name);
    await pause(250);
  }
  return files.length;
}

/** Bundle files into one .zip and save it. */
export async function saveFilesAsZip(files: NamedFile[], zipName: string): Promise<boolean> {
  const { zipSync } = await import('fflate');
  const entries: Record<string, Uint8Array> = {};
  for (const f of files) entries[f.name] = new Uint8Array(await f.blob.arrayBuffer());
  // Images are already compressed — store without deflate.
  const zipped = zipSync(entries, { level: 0 });
  return saveFile(zipped, zipName.endsWith('.zip') ? zipName : `${zipName}.zip`, 'application/zip');
}
