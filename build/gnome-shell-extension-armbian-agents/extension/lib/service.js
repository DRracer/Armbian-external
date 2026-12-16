// Runs armbian-agents and watches its status file.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {STATUS_FILE, readJson} from './paths.js';

const REFRESH_SECONDS = 600;
// Opening the panel asks again only when the last answer is older than this.
const FRESH_SECONDS = 60;

// Start a command and forget it.
export function spawn(argv) {
    try {
        const proc = Gio.Subprocess.new(argv, Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
        proc.wait_async(null, () => {});
    } catch (e) {
        console.warn(`armbian-agents: ${argv.join(' ')}: ${e.message}`);
    }
}

// armbian-agents login: one JSON event for each line of output.
export class Login {
    constructor(agent, onEvent) {
        this._onEvent = onEvent;
        this._cancel = new Gio.Cancellable();
        this._proc = Gio.Subprocess.new(['armbian-agents', 'login', agent],
            Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
        this._out = new Gio.DataInputStream({base_stream: this._proc.get_stdout_pipe()});
        this._read();
        this._proc.wait_async(null, (p, res) => {
            try {
                p.wait_finish(res);
            } catch {}
            if (!p.get_successful())
                this._onEvent({event: 'exit'});
        });
    }

    _read() {
        this._out.read_line_async(GLib.PRIORITY_DEFAULT, this._cancel, (s, res) => {
            let line;
            try {
                [line] = s.read_line_finish_utf8(res);
            } catch {
                return;
            }
            if (line === null)
                return;
            try {
                this._onEvent(JSON.parse(line));
            } catch {}
            this._read();
        });
    }

    send(text) {
        try {
            const stdin = this._proc.get_stdin_pipe();
            stdin.write_all(new TextEncoder().encode(`${text}\n`), null);
            stdin.flush(null);
        } catch (e) {
            console.warn(`armbian-agents: login input: ${e.message}`);
        }
    }

    stop() {
        this._cancel.cancel();
        this._onEvent = () => {};
        this._proc.send_signal(15);
    }
}

export class StatusService {
    constructor(onChanged) {
        this._onChanged = onChanged;
        this._running = false;
        this._again = false;
        this.status = readJson(STATUS_FILE) ?? {agents: []};

        const file = Gio.File.new_for_path(STATUS_FILE);
        GLib.mkdir_with_parents(file.get_parent().get_path(), 0o755);
        this._monitor = file.monitor_file(Gio.FileMonitorFlags.WATCH_MOVES, null);
        this._monitor.connect('changed', () => this._reload());

        this.refresh();
        this._timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, REFRESH_SECONDS, () => {
            this.refresh();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _reload() {
        const status = readJson(STATUS_FILE);
        if (status) {
            this.status = status;
            this._onChanged();
        }
    }

    get agents() {
        return this.status.agents ?? [];
    }

    get defaultAgent() {
        return this.status.default ?? '';
    }

    get age() {
        const updated = Date.parse(this.status.updated ?? '');
        return isNaN(updated) ? Infinity : (Date.now() - updated) / 1000;
    }

    refreshIfOld() {
        if (this.age > FRESH_SECONDS)
            this.refresh();
    }

    refresh() {
        if (this._destroyed)
            return;
        if (this._running) {
            this._again = true;
            return;
        }
        this._running = true;
        try {
            const proc = Gio.Subprocess.new(['armbian-agents', 'status', '--refresh'],
                Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
            proc.wait_async(null, () => this._finished());
        } catch (e) {
            console.warn(`armbian-agents: ${e.message}`);
            this._running = false;
        }
    }

    _finished() {
        this._running = false;
        // A refresh that ends after destroy() starts nothing new.
        if (this._destroyed)
            return;
        this._reload();
        if (this._again) {
            this._again = false;
            this.refresh();
        }
    }

    destroy() {
        this._destroyed = true;
        GLib.source_remove(this._timer);
        this._monitor.cancel();
        this._onChanged = () => {};
    }
}
