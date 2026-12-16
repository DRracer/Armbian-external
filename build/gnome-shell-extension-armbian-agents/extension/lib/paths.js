// Files that the extension shares with armbian-agents.

import GLib from 'gi://GLib';

export const LOGOS = '/usr/share/armbian-agents/logos';
export const STATUS_FILE = GLib.build_filenamev(
    [GLib.get_user_state_dir(), 'armbian', 'agents', 'status.json']);

const decoder = new TextDecoder();

export function readJson(path) {
    try {
        const [ok, bytes] = GLib.file_get_contents(path);
        return ok ? JSON.parse(decoder.decode(bytes)) : null;
    } catch {
        return null;
    }
}
