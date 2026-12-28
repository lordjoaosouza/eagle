import Atk from 'gi://Atk';
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const SOCKET = GLib.build_filenamev([GLib.get_user_config_dir(), 'eagle', 'agente.sock']);
const BUS_NAME = 'dev.eagle.Panel';
const ANSWER_SECONDS = 3;
const RETRY_SECONDS = 3;
const NO_TIMEOUT = 0;
const DETAIL_OPACITY = 160;

function whenDone(start, finish) {
    return new Promise((resolve, reject) => {
        start((source, result) => {
            try {
                resolve(finish(source, result));
            } catch (e) {
                reject(e);
            }
        });
    });
}

class AgentConnection {
    static async open(command, timeout, cancellable) {
        const address = Gio.UnixSocketAddress.new(SOCKET);
        const stream = await whenDone(
            done => new Gio.SocketClient({timeout}).connect_async(address, cancellable, done),
            (client, result) => client.connect_finish(result));
        const connection = new AgentConnection(stream, cancellable);
        try {
            await connection._send(command);
        } catch (e) {
            connection.close();
            throw e;
        }
        return connection;
    }

    constructor(stream, cancellable) {
        this._stream = stream;
        this._input = new Gio.DataInputStream({base_stream: stream.get_input_stream()});
        this._cancellable = cancellable;
    }

    async _send(command) {
        const line = new TextEncoder().encode(`${JSON.stringify(command)}\n`);
        const output = this._stream.get_output_stream();
        await whenDone(
            done => output.write_all_async(line, GLib.PRIORITY_DEFAULT, this._cancellable, done),
            (_output, result) => output.write_all_finish(result));
    }

    readLine() {
        return whenDone(
            done => this._input.read_line_async(GLib.PRIORITY_DEFAULT, this._cancellable, done),
            (input, result) => input.read_line_finish_utf8(result)[0]);
    }

    close() {
        this._stream.close(null);
    }
}

async function ask(command, cancellable) {
    let connection = null;
    try {
        connection = await AgentConnection.open(command, ANSWER_SECONDS, cancellable);
        return JSON.parse(await connection.readLine());
    } catch {
        return null;
    } finally {
        connection?.close();
    }
}

function createLogo(extensionPath, name) {
    const icon = new St.Icon({
        gicon: Gio.icon_new_for_string(`${extensionPath}/os/${name}.png`),
        style_class: 'popup-menu-icon',
    });
    const tint = new Clutter.ColorizeEffect();
    icon.add_effect(tint);
    icon.connect('style-changed', () => {
        tint.tint = icon.get_theme_node().get_foreground_color();
    });
    return icon;
}

const ActionItem = GObject.registerClass(
class EagleActionItem extends PopupMenu.PopupBaseMenuItem {
    _init(action, extensionPath) {
        super._init();
        if (action.icon)
            this.add_child(createLogo(extensionPath, action.icon));
        this.label = new St.Label({
            text: action.text,
            x_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        this.add_child(this.label);
        this.label_actor = this.label;
        if (action.detail)
            this._addDetail(action.detail);
        else if (action.on)
            this._addCheckMark();
        if (!action.enabled)
            this.setSensitive(false);
        this.connect('activate', () => ask(action.cmd, null));
    }

    _addDetail(text) {
        this.add_child(new St.Label({
            text,
            style_class: 'eagle-detail',
            y_align: Clutter.ActorAlign.CENTER,
            opacity: DETAIL_OPACITY,
        }));
    }

    _addCheckMark() {
        this.add_child(new St.Icon({
            icon_name: 'ornament-check-symbolic',
            style_class: 'popup-menu-icon',
        }));
        this.add_accessible_state(Atk.StateType.CHECKED);
    }
});

function createTitle(text) {
    const title = new PopupMenu.PopupMenuItem(text);
    title.setSensitive(false);
    return title;
}

function createMenuItem(item, extensionPath) {
    switch (item.kind) {
    case 'line': return new PopupMenu.PopupSeparatorMenuItem();
    case 'title': return createTitle(item.text);
    default: return new ActionItem(item, extensionPath);
    }
}

const Indicator = GObject.registerClass(
class EagleIndicator extends PanelMenu.Button {
    _init(extensionPath) {
        super._init(0.5, 'Eagle');
        this._extensionPath = extensionPath;
        this._cancellable = new Gio.Cancellable();
        this._retry = 0;
        this._icon = new St.Icon({style_class: 'system-status-icon'});
        this.add_child(this._icon);
        this._setLit(false);
        this.visible = false;
        this.menu.connect('open-state-changed', (_menu, isOpen) => {
            if (isOpen)
                this._update(true);
        });
        this.connect('destroy', () => this._stop());
        this._follow();
    }

    _stop() {
        this._cancellable.cancel();
        if (this._retry)
            GLib.source_remove(this._retry);
        this._retry = 0;
    }

    _setLit(isLit) {
        if (isLit === this._isLit)
            return;
        this._isLit = isLit;
        const name = isLit ? 'eagle-on' : 'eagle';
        this._icon.gicon = Gio.icon_new_for_string(`${this._extensionPath}/${name}-symbolic.svg`);
    }

    async _follow() {
        await this._updateOnEveryChange();
        if (this._cancellable.is_cancelled())
            return;
        this.visible = false;
        this.menu.close();
        this._retry = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, RETRY_SECONDS, () => {
            this._retry = 0;
            this._follow();
            return GLib.SOURCE_REMOVE;
        });
    }

    async _updateOnEveryChange() {
        let connection = null;
        try {
            connection = await AgentConnection.open('Watch', NO_TIMEOUT, this._cancellable);
            do {
                await this._update(false);
            } while (await connection.readLine() !== null);
        } catch (e) {
            if (!(e instanceof GLib.Error))
                console.error(e);
        } finally {
            connection?.close();
        }
    }

    async _update(isOpening) {
        const menu = await ask({Menu: isOpening}, this._cancellable);
        if (this._cancellable.is_cancelled())
            return;
        this.visible = menu !== null;
        if (!menu)
            return;
        this._setLit(menu.lit);
        this.accessible_name = menu.title;
        this.menu.removeAll();
        for (const item of menu.items)
            this.menu.addMenuItem(createMenuItem(item, this._extensionPath));
    }
});

export default class EagleExtension extends Extension {
    enable() {
        this._indicator = new Indicator(this.path);
        Main.panel.addToStatusArea(this.uuid, this._indicator);
        this._busName = Gio.bus_own_name(
            Gio.BusType.SESSION, BUS_NAME, Gio.BusNameOwnerFlags.NONE, null, null, null);
    }

    disable() {
        Gio.bus_unown_name(this._busName);
        this._busName = 0;
        this._indicator.destroy();
        this._indicator = null;
    }
}
