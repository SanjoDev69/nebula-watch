import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export default class NebulaTrackSensor extends Extension {
    enable() {
        this._busy = false;
        this._timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 2, () => {
            this._send();
            return GLib.SOURCE_CONTINUE;
        });
        this._send();
    }
    _send() {
        if (this._busy) return;
        const window = global.display.get_focus_window();
        const runtime = GLib.getenv('XDG_RUNTIME_DIR');
        if (!window || !runtime) return;
        let idle = false;
        let idle_known = false;
        try {
            idle = global.backend.get_core_idle_monitor().get_idletime() >= 300000;
            idle_known = true;
        } catch (_) {}
        const sample = {
            name: window.get_wm_class() || 'Unknown',
            pid: window.get_pid() > 0 ? window.get_pid() : null,
            executable: null,
            title: window.get_title() || '',
            idle,
            idle_known,
            private: false,
        };
        const client = new Gio.SocketClient();
        const address = new Gio.UnixSocketAddress({path: runtime + '/nebulatrack-sensor.sock'});
        this._busy = true;
        client.connect_async(address, null, (source, result) => {
            try {
                const connection = source.connect_finish(result);
                const bytes = new TextEncoder().encode(JSON.stringify(sample));
                connection.get_output_stream().write_all_async(bytes, GLib.PRIORITY_DEFAULT, null, (stream, res) => {
                    try { stream.write_all_finish(res); } catch (_) {}
                    connection.close_async(GLib.PRIORITY_DEFAULT, null, (conn, closeRes) => {
                        try { conn.close_finish(closeRes); } catch (_) {}
                        this._busy = false;
                    });
                });
            } catch (_) { this._busy = false; }
        });
    }
    disable() {
        if (this._timer) GLib.source_remove(this._timer);
        this._timer = 0;
    }
}
