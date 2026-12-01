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
