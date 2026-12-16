// Armbian Agents: sign-in and usage limits of AI coding agents in the top
// bar. The armbian-agents package collects the records that this shows.

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {AgentsButton} from './lib/button.js';

export default class ArmbianAgentsExtension extends Extension {
    enable() {
        this.initTranslations();
        this._button = new AgentsButton(this.path);
        Main.panel.addToStatusArea(this.uuid, this._button);
    }

    disable() {
        this._button?.destroy();
        this._button = null;
    }
}
