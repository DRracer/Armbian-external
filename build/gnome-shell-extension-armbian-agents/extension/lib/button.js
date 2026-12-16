// The top bar button that opens the agents panel.

import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {gettext as _} from 'resource:///org/gnome/shell/extensions/extension.js';
import {AgentsView} from './panel.js';

// The Tiling Shell button of the Armbian GNOME image. It sits next to the
// robot and gets the same small padding, so the two icons form one group.
const NEIGHBOUR = 'tilingshell@ferrarodomenico.com';
const NEIGHBOUR_CLASS = 'armbian-agents-neighbour';

export const AgentsButton = GObject.registerClass(
class AgentsButton extends PanelMenu.Button {
    _init(path) {
        super._init(0.5, _('AI agents'));
        this.add_style_class_name('armbian-agents-button');
        const gicon = Gio.icon_new_for_string(`${path}/icons/armbian-agents-symbolic.svg`);
        this.add_child(new St.Icon({gicon, style_class: 'system-status-icon'}));

        this._view = new AgentsView(gicon, () => this.menu.close());
        const section = new PopupMenu.PopupMenuSection();
        section.actor.add_child(this._view.actor);
        this.menu.addMenuItem(section);
        this.menu.actor.add_style_class_name('armbian-agents-menu');
        this.menu.connect('open-state-changed', (m, open) => this._view.openChanged(open));

        // Tiling Shell can start before or after this extension.
        this._groupNeighbour();
        this._boxAddedId = Main.panel._rightBox.connect('child-added', () => this._groupNeighbour());
    }

    _groupNeighbour() {
        const neighbour = Main.panel.statusArea[NEIGHBOUR];
        if (!neighbour || neighbour === this._neighbour)
            return;
        this._neighbour = neighbour;
        neighbour.add_style_class_name(NEIGHBOUR_CLASS);
        neighbour.connectObject('destroy', () => (this._neighbour = null), this);
    }

    destroy() {
        Main.panel._rightBox.disconnect(this._boxAddedId);
        if (this._neighbour) {
            this._neighbour.disconnectObject(this);
            this._neighbour.remove_style_class_name(NEIGHBOUR_CLASS);
            this._neighbour = null;
        }
        this._view.destroy();
        super.destroy();
    }
});
