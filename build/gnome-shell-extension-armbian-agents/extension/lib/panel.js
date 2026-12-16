// The agents panel: one line for each agent, with its limits or a sign-in
// button, and a page that follows a sign-in.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Pango from 'gi://Pango';
import St from 'gi://St';

import {gettext as _} from 'resource:///org/gnome/shell/extensions/extension.js';

import {LOGOS} from './paths.js';
import {StatusService, Login, spawn} from './service.js';

const ALARM = 0.9;

// "{name} is {n}" with {name: …, n: …}.
function format(text, values) {
    return text.replace(/\{(\w+)\}/g, (m, key) => String(values[key] ?? m));
}

function kindName(kind) {
    return {session: _('Session'), week: _('Week'), month: _('Month')}[kind] ?? kind;
}

function timeLeft(resetsAt) {
    const ms = Date.parse(resetsAt) - Date.now();
    if (!(ms > 0))
        return '';
    const minutes = Math.floor(ms / 60000);
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);
    if (days > 0)
        return format(_('{d} d {h} h'), {d: days, h: hours % 24});
    if (hours > 0)
        return format(_('{h} h {m} min'), {h: hours, m: minutes % 60});
    return format(_('{m} min'), {m: Math.max(1, minutes)});
}

function tokenCount(n) {
    if (n >= 1e9)
        return `${(n / 1e9).toFixed(1)} B`;
    if (n >= 1e6)
        return `${(n / 1e6).toFixed(1)} M`;
    if (n >= 1e3)
        return `${(n / 1e3).toFixed(1)} k`;
    return String(n);
}

function textLabel(text, style, props = {}) {
    const l = new St.Label({text: String(text ?? ''), style_class: style, y_align: Clutter.ActorAlign.CENTER, ...props});
    l.clutter_text.ellipsize = Pango.EllipsizeMode.END;
    return l;
}

function wrapLabel(text, style) {
    const l = new St.Label({text: String(text ?? ''), style_class: style, x_expand: true});
    l.clutter_text.line_wrap = true;
    l.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;
    return l;
}

function iconButton(iconName, title, onClick, style = 'armbian-agents-icon-button') {
    const b = new St.Button({style_class: style, can_focus: true, accessible_name: title,
        child: new St.Icon({icon_name: iconName, icon_size: 16}), y_align: Clutter.ActorAlign.CENTER});
    b.connect('clicked', onClick);
    return b;
}

function textButton(text, onClick, style = 'armbian-agents-button') {
    const b = new St.Button({style_class: style, can_focus: true, label: text, y_align: Clutter.ActorAlign.CENTER,
        x_align: Clutter.ActorAlign.START});
    b.connect('clicked', onClick);
    return b;
}

function logo(id) {
    return new St.Icon({gicon: Gio.FileIcon.new(Gio.File.new_for_path(`${LOGOS}/${id}.svg`)), icon_size: 22,
        style_class: 'armbian-agents-logo'});
}

function meter(share, alarm) {
    const track = new St.Widget({style_class: 'armbian-agents-meter', x_expand: true, y_align: Clutter.ActorAlign.CENTER});
    const fill = new St.Widget({style_class: alarm ? 'armbian-agents-meter-fill alarm' : 'armbian-agents-meter-fill'});
    track.add_child(fill);
    const part = Math.max(0, Math.min(1, share));
    track.connect('notify::width', () => fill.set_width(Math.round(track.width * part)));
    return track;
}

export class AgentsView {
    // close(): closes the menu that holds the view.
    constructor(gicon, close) {
        this._gicon = gicon;
        this._close = close;
        this._login = null;
        this._page = null;
        this.actor = new St.BoxLayout({style_class: 'armbian-agents-panel', vertical: true, x_expand: true});
        this._entry = new St.Entry({style_class: 'armbian-agents-entry', can_focus: true, x_expand: true,
            hint_text: _('Code')});
        this._entry.clutter_text.connect('activate', () => this._sendCode());
        this._service = new StatusService(() => {
            if (!this._page)
                this._render();
        });
        this._render();
    }

    openChanged(open) {
        if (open) {
            this._service.refreshIfOld();
            this._render();
        } else if (this._page?.finished) {
            this._page = null;
        }
    }

    // ------------------------------------------------------------ drawing

    _render() {
        this._entry.get_parent()?.remove_child(this._entry);
        this.actor.destroy_all_children();
        this.actor.add_child(this._header());
        this.actor.add_child(new St.Widget({style_class: 'armbian-agents-separator', x_expand: true}));
        if (this._page)
            this._renderLogin();
        else
            this._renderAgents();
    }

    _header() {
        const box = new St.BoxLayout({style_class: 'armbian-agents-header', x_expand: true});
        box.add_child(new St.Icon({gicon: this._gicon, icon_size: 28}));
        const text = new St.BoxLayout({vertical: true, x_expand: true, y_align: Clutter.ActorAlign.CENTER});
        const signedIn = this._service.agents.filter(a => a.signedIn);
        let subtitle;
        if (this._page)
            subtitle = this._page.name;
        else if (signedIn.length === 0)
            subtitle = _('Sign in to an agent. The first one becomes the default.');
        else
            subtitle = format(_('Tokens today: {n}'), {n: tokenCount(signedIn.reduce((s, a) => s + (a.tokens?.today ?? 0), 0))});
        text.add_child(textLabel(_('AI agents'), 'armbian-agents-title'));
        text.add_child(wrapLabel(subtitle, 'armbian-agents-subtitle'));
        box.add_child(text);
        if (this._page) {
            box.add_child(iconButton('window-close-symbolic', _('Back'), () => this._endLogin()));
        } else {
            box.add_child(iconButton('view-refresh-symbolic', _('Check again'), () => this._service.refresh()));
            if (this._service.defaultAgent)
                box.add_child(iconButton('utilities-terminal-symbolic', _('Start the default agent'), () => this._run(null)));
        }
        return box;
    }

    _renderAgents() {
        const list = new St.BoxLayout({vertical: true, style_class: 'armbian-agents-list'});
        for (const agent of this._service.agents)
            list.add_child(this._agentLine(agent));
        this.actor.add_child(list);
    }

    _agentLine(agent) {
        const box = new St.BoxLayout({vertical: true, style_class: 'armbian-agents-agent', x_expand: true});
        const head = new St.BoxLayout({style_class: 'armbian-agents-agent-head', x_expand: true});
        head.add_child(logo(agent.id));
        const names = new St.BoxLayout({x_expand: true, style_class: 'armbian-agents-names'});
        names.add_child(textLabel(agent.name, 'armbian-agents-name'));
        if (agent.signedIn && agent.plan)
            names.add_child(textLabel(agent.plan, 'armbian-agents-plan'));
        head.add_child(names);

        if (agent.signedIn) {
            const isDefault = this._service.defaultAgent === agent.id;
            const star = iconButton(isDefault ? 'starred-symbolic' : 'non-starred-symbolic',
                isDefault ? _('Default agent') : _('Make this the default agent'), () => this._makeDefault(agent));
            if (isDefault)
                star.add_style_class_name('starred');
            head.add_child(star);
            head.add_child(iconButton('utilities-terminal-symbolic', format(_('Start {name}'), {name: agent.name}),
                () => this._run(agent.id)));
        } else {
            head.add_child(textButton(_('Sign in'), () => this._startLogin(agent)));
        }
        box.add_child(head);

        if (agent.signedIn) {
            for (const limit of agent.limits ?? []) {
                let title = kindName(limit.kind);
                if (limit.label)
                    title = format(_('{window}, {model}'), {window: title, model: limit.label});
                const row = new St.BoxLayout({style_class: 'armbian-agents-limit', x_expand: true});
                row.add_child(textLabel(title, 'armbian-agents-limit-title'));
                row.add_child(meter(limit.used, limit.used >= ALARM));
                row.add_child(textLabel(`${Math.round(limit.used * 100)} %`, 'armbian-agents-limit-used'));
                row.add_child(textLabel(timeLeft(limit.resetsAt), 'armbian-agents-limit-left'));
                box.add_child(row);
            }
        }
        if (agent.expired) {
            box.add_child(textButton(_('Sign in again'), () => this._startLogin(agent), 'armbian-agents-link'));
        } else if (agent.note) {
            box.add_child(wrapLabel(agent.stale ? format(_('Old values. {note}'), {note: agent.note}) : agent.note,
                'armbian-agents-note'));
        }
        return box;
    }

    _renderLogin() {
        const page = this._page;
        this.actor.add_child(wrapLabel(page.text, page.error ? 'armbian-agents-status error' : 'armbian-agents-status'));
        if (page.code) {
            this.actor.add_child(wrapLabel(_('Confirm this code on the sign-in page:'), 'armbian-agents-hint'));
            this.actor.add_child(textLabel(page.code, 'armbian-agents-code', {x_align: Clutter.ActorAlign.CENTER}));
        }
        if (page.input) {
            this.actor.add_child(wrapLabel(page.input, 'armbian-agents-hint'));
            this.actor.add_child(this._entry);
            GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                if (this._entry.get_stage())
                    this._entry.grab_key_focus();
                return GLib.SOURCE_REMOVE;
            });
        }
        if (page.url && !page.finished)
            this.actor.add_child(textButton(_('Open the sign-in page again'), () => spawn(['xdg-open', page.url]), 'armbian-agents-link'));
        if (page.finished)
            this.actor.add_child(textButton(_('Back to the agents'), () => this._endLogin(), 'armbian-agents-link'));
    }

    // ------------------------------------------------------------ actions

    _startLogin(agent) {
        this._login?.stop();
        this._page = {name: agent.name, text: _('Starting…'), url: '', code: '', input: '', finished: false, error: false};
        this._entry.set_text('');
        try {
            this._login = new Login(agent.id, event => this._loginEvent(event));
        } catch (e) {
            Object.assign(this._page, {text: e.message, finished: true, error: true});
        }
        this._render();
    }

    _loginEvent(event) {
        const page = this._page;
        if (!page)
            return;
        switch (event.event) {
        case 'status': page.text = event.text; break;
        case 'url': page.url = event.url; break;
        case 'code': page.code = event.code; break;
        case 'input': page.input = event.text; break;
        case 'done':
            this._login = null;
            this._page = null;
            this._service.refresh();
            break;
        case 'terminal':
            // The sign-in goes on in a terminal window: the status file
            // shows its result when it ends.
            Object.assign(page, {text: event.text, finished: true, input: ''});
            this._login = null;
            break;
        case 'error':
        case 'exit':
            if (page.finished)
                return;
            Object.assign(page, {text: event.text ?? _('The sign-in did not finish.'), finished: true, error: true, input: ''});
            this._login = null;
            break;
        default:
            return;
        }
        this._render();
    }

    _sendCode() {
        const code = this._entry.get_text().trim();
        if (!code || !this._login)
            return;
        this._login.send(code);
        this._entry.set_text('');
        this._page.input = '';
        this._page.text = _('Checking the code…');
        this._render();
    }

    _endLogin() {
        this._login?.stop();
        this._login = null;
        this._page = null;
        this._render();
    }

    _makeDefault(agent) {
        if (this._service.defaultAgent === agent.id)
            return;
        this._service.status.default = agent.id;
        this._render();
        spawn(['armbian-agents', 'default', agent.id]);
    }

    _run(id) {
        this._close();
        spawn(id ? ['armbian-agents', 'run', id] : ['armbian-agents', 'run']);
    }

    destroy() {
        this._login?.stop();
        this._service.destroy();
        this._entry.destroy();
        this.actor.destroy();
    }
}
