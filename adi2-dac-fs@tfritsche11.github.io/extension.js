import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import * as Slider from 'resource:///org/gnome/shell/ui/slider.js';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

const SERVICE_NAME = 'io.github.tfritsche11.ADI2Control';
const OBJECT_PATH = '/io/github/tfritsche11/ADI2Control';
const INTERFACE_NAME = 'io.github.tfritsche11.ADI2Control';

const VOL_MIN = -114.5;
const VOL_MAX = 6.0;
const BALANCE_MIN = -1.0;
const BALANCE_MAX = 1.0;
const GAIN_MIN = -12.0;
const GAIN_MAX = 12.0;

// Outputs with their own stored settings (volume, source, balance, EQ, loudness).
const OUTPUTS = [
    { index: 0, label: 'Line Out' },
    { index: 1, label: 'Phones/IEM' },
];

const SOURCES = [
    { index: 0, label: 'Auto' },
    { index: 1, label: 'SPDIF coax' },
    { index: 2, label: 'Optical' },
    { index: 3, label: 'USB' },
    { index: 4, label: 'USB (Rec coax)' },
    { index: 5, label: 'USB (Rec opt.)' },
];

const INTROSPECTION_XML = `
<node>
  <interface name="io.github.tfritsche11.ADI2Control">
    <method name="GetOutput">
      <arg direction="out" type="u" name="output"/>
    </method>
    <method name="SetOutput">
      <arg direction="in" type="u" name="output"/>
    </method>
    <method name="GetConnectionStatus">
      <arg direction="out" type="b" name="connected"/>
      <arg direction="out" type="s" name="detail"/>
    </method>
    <method name="GetVolume">
      <arg direction="out" type="d" name="dB"/>
    </method>
    <method name="SetVolume">
      <arg direction="in" type="d" name="dB"/>
    </method>
    <method name="GetSource">
      <arg direction="out" type="u" name="index"/>
    </method>
    <method name="SetSource">
      <arg direction="in" type="u" name="index"/>
    </method>
    <method name="GetBalance">
      <arg direction="out" type="d" name="value"/>
    </method>
    <method name="SetBalance">
      <arg direction="in" type="d" name="value"/>
    </method>
    <method name="GetBassTrebleEnabled">
      <arg direction="out" type="b" name="enabled"/>
    </method>
    <method name="SetBassTrebleEnabled">
      <arg direction="in" type="b" name="enabled"/>
    </method>
    <method name="GetBassGain">
      <arg direction="out" type="d" name="dB"/>
    </method>
    <method name="SetBassGain">
      <arg direction="in" type="d" name="dB"/>
    </method>
    <method name="GetTrebleGain">
      <arg direction="out" type="d" name="dB"/>
    </method>
    <method name="SetTrebleGain">
      <arg direction="in" type="d" name="dB"/>
    </method>
    <method name="GetLoudnessEnabled">
      <arg direction="out" type="b" name="enabled"/>
    </method>
    <method name="SetLoudnessEnabled">
      <arg direction="in" type="b" name="enabled"/>
    </method>

    <signal name="ConnectionStatusChanged">
      <arg type="b" name="connected"/>
      <arg type="s" name="detail"/>
    </signal>
    <signal name="OutputChanged">
      <arg type="u" name="output"/>
    </signal>
    <signal name="VolumeChanged">
      <arg type="d" name="dB"/>
    </signal>
    <signal name="SourceChanged">
      <arg type="u" name="index"/>
    </signal>
    <signal name="BalanceChanged">
      <arg type="d" name="value"/>
    </signal>
    <signal name="BassTrebleEnabledChanged">
      <arg type="b" name="enabled"/>
    </signal>
    <signal name="BassGainChanged">
      <arg type="d" name="dB"/>
    </signal>
    <signal name="TrebleGainChanged">
      <arg type="d" name="dB"/>
    </signal>
    <signal name="LoudnessEnabledChanged">
      <arg type="b" name="enabled"/>
    </signal>
  </interface>
</node>`;

function dbToFraction(db, min, max) {
    return (db - min) / (max - min);
}

function fractionToDb(fraction, min, max) {
    return fraction * (max - min) + min;
}

function formatDb(value) {
    return `${value.toFixed(1)} dB`;
}

function clamp(value, min, max) {
    return Math.max(min, Math.min(max, value));
}

function unpackSingle(variant) {
    const unpacked = variant.deep_unpack();
    return Array.isArray(unpacked) ? unpacked[0] : unpacked;
}

export default class Adi2DacFsExtension extends Extension {
    enable() {
        this._proxy = null;
        this._signalIds = [];
        this._updating = false;
        this._connected = false;
        this._currentSource = 0;
        this._sourceButtons = new Map();
        this._outputButtons = new Map();
        this._currentOutput = 0;
        this._muteSavedVolume = 0.0;

        this._createProxy();
        this._buildIndicator();
        this._buildMenu();
        this._connectSignals();
        this._refreshAll();

        // Right side of the top bar (header bar) by default
        Main.panel.addToStatusArea('adi2-dac-fs', this._indicator, 0, 'right');
    }

    disable() {
        this._disconnectSignals();

        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }

        this._proxy = null;
    }

    _createProxy() {
        const ifaceInfo = Gio.DBusInterfaceInfo.new_for_xml(INTROSPECTION_XML);
        try {
            this._proxy = Gio.DBusProxy.new_for_bus_sync(
                Gio.BusType.SESSION,
                Gio.DBusProxyFlags.NONE,
                ifaceInfo,
                SERVICE_NAME,
                OBJECT_PATH,
                INTERFACE_NAME,
                null
            );
        } catch (e) {
            logError(e, 'ADI-2 DAC FS: failed to create D-Bus proxy');
            this._proxy = null;
        }
    }

    _buildIndicator() {
        this._indicator = new PanelMenu.Button(0.0, 'RME ADI-2 DAC FS');
        this._panelIcon = new St.Icon({
            gicon: Gio.icon_new_for_string(`${this.path}/icons/adi2-dac-symbolic.svg`),
            style_class: 'system-status-icon',
        });
        this._indicator.add_child(this._panelIcon);
        this._indicator.menu.box.add_style_class_name('adi2-popup');
    }

    _buildMenu() {
        const menu = this._indicator.menu;

        // Header
        const headerItem = new PopupMenu.PopupMenuItem('RME ADI-2 DAC FS', {
            reactive: false,
            activate: false,
            style_class: 'adi2-header-item popup-menu-item',
        });
        headerItem.label.set_style_class_name('adi2-header-label');
        menu.addMenuItem(headerItem);

        // Connection status detail
        this._statusItem = new PopupMenu.PopupMenuItem('', {
            reactive: false,
            activate: false,
            style_class: 'adi2-status-item popup-menu-item',
        });
        this._statusItem.label.set_style_class_name('adi2-status-label');
        this._statusItem.hide();
        menu.addMenuItem(this._statusItem);

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Active output: the controls below show and change this output's settings
        const outputItem = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
            style_class: 'adi2-source-item popup-menu-item',
        });
        const outputRow = new St.BoxLayout({
            style_class: 'adi2-source-row',
            x_expand: true,
        });
        for (const out of OUTPUTS) {
            const button = new St.Button({
                label: out.label,
                toggle_mode: true,
                style_class: 'adi2-source-button',
                accessible_name: `Output, ${out.label}`,
                x_expand: true,
            });
            button.connect('clicked', () => this._onOutputClicked(out.index));
            this._outputButtons.set(out.index, button);
            outputRow.add_child(button);
        }
        outputItem.add_child(outputRow);
        menu.addMenuItem(outputItem);

        // Volume row
        const volumeItem = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
            style_class: 'adi2-row-item popup-menu-item',
        });
        this._muteButton = new St.Button({
            style_class: 'adi2-icon-button',
            child: new St.Icon({
                icon_name: 'audio-volume-high-symbolic',
                style_class: 'adi2-icon',
            }),
            accessible_name: 'Mute',
        });
        this._muteButton.connect('clicked', this._onMuteClicked.bind(this));

        this._volumeSlider = new Slider.Slider(0.5);
        this._volumeSlider.value = dbToFraction(0.0, VOL_MIN, VOL_MAX);
        this._volumeSlider.accessible_name = 'Volume';
        this._volumeSlider.add_style_class_name('adi2-slider');
        this._volumeSlider.x_expand = true;
        this._volumeSlider.connect('notify::value', this._onVolumeChanged.bind(this));
        this._volumeSlider.connect('drag-end', this._onVolumeChanged.bind(this));

        this._volumeLabel = new St.Label({
            text: '0.0 dB',
            style_class: 'adi2-value-label',
        });

        volumeItem.add_child(this._muteButton);
        volumeItem.add_child(this._volumeSlider);
        volumeItem.add_child(this._volumeLabel);
        menu.addMenuItem(volumeItem);

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Output source
        const sourceItem = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
            style_class: 'adi2-source-item popup-menu-item',
        });
        const sourceBox = new St.BoxLayout({ style_class: 'adi2-source-box' });
        // GNOME 48 added 'orientation' and GNOME 51 removed 'vertical'
        if ('orientation' in sourceBox)
            sourceBox.orientation = Clutter.Orientation.VERTICAL;
        else
            sourceBox.vertical = true;
        const sourceLabel = new St.Label({
            text: 'Source',
            style_class: 'adi2-source-title',
        });
        sourceBox.add_child(sourceLabel);

        const row1 = new St.BoxLayout({ style_class: 'adi2-source-row' });
        const row2 = new St.BoxLayout({ style_class: 'adi2-source-row' });
        for (const src of SOURCES) {
            const button = new St.Button({
                label: src.label,
                toggle_mode: true,
                style_class: 'adi2-source-button',
                accessible_name: `Output source, ${src.label}`,
                x_expand: true,
            });
            button.connect('clicked', () => this._onSourceClicked(src.index));
            this._sourceButtons.set(src.index, button);
            if (src.index < 4) {
                row1.add_child(button);
            } else {
                row2.add_child(button);
            }
        }
        sourceBox.add_child(row1);
        sourceBox.add_child(row2);
        sourceItem.add_child(sourceBox);
        menu.addMenuItem(sourceItem);

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Balance row
        const balanceItem = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
            style_class: 'adi2-row-item popup-menu-item',
        });
        const balanceLeft = new St.Label({
            text: 'L',
            style_class: 'adi2-balance-label',
        });
        this._balanceSlider = new Slider.Slider(0.5);
        this._balanceSlider.accessible_name = 'Balance';
        this._balanceSlider.add_style_class_name('adi2-slider');
        this._balanceSlider.x_expand = true;
        this._balanceSlider.connect('notify::value', this._onBalanceChanged.bind(this));
        this._balanceSlider.connect('drag-end', this._onBalanceChanged.bind(this));
        const balanceRight = new St.Label({
            text: 'R',
            style_class: 'adi2-balance-label',
        });
        balanceItem.add_child(balanceLeft);
        balanceItem.add_child(this._balanceSlider);
        balanceItem.add_child(balanceRight);
        menu.addMenuItem(balanceItem);

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Bass/Treble toggle
        this._bassTrebleSwitch = new PopupMenu.PopupSwitchMenuItem('Bass/Treble', false);
        this._bassTrebleSwitch.connect('toggled', this._onBassTrebleToggled.bind(this));
        menu.addMenuItem(this._bassTrebleSwitch);

        // Bass gain row
        this._bassItem = this._createGainRow('Bass Gain', GAIN_MIN, GAIN_MAX, 'SetBassGain');
        this._bassItem.add_style_class_name('adi2-gain-row');
        menu.addMenuItem(this._bassItem);
        this._bassItem.hide();

        // Treble gain row
        this._trebleItem = this._createGainRow('Treble Gain', GAIN_MIN, GAIN_MAX, 'SetTrebleGain');
        this._trebleItem.add_style_class_name('adi2-gain-row');
        menu.addMenuItem(this._trebleItem);
        this._trebleItem.hide();

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Loudness toggle
        this._loudnessSwitch = new PopupMenu.PopupSwitchMenuItem('Loudness', false);
        this._loudnessSwitch.connect('toggled', this._onLoudnessToggled.bind(this));
        menu.addMenuItem(this._loudnessSwitch);

        this._setConnected(false, 'Waiting for D-Bus service…');
    }

    _createGainRow(labelText, min, max, methodName) {
        const item = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
            style_class: 'adi2-row-item popup-menu-item',
        });
        const label = new St.Label({
            text: labelText,
            style_class: 'adi2-gain-label',
        });
        const slider = new Slider.Slider(0.5);
        slider.accessible_name = labelText;
        slider.add_style_class_name('adi2-slider');
        slider.x_expand = true;
        slider.connect('notify::value', s => this._onGainChanged(s, min, max, item._valueLabel, methodName));
        slider.connect('drag-end', s => this._onGainChanged(s, min, max, item._valueLabel, methodName));

        const valueLabel = new St.Label({
            text: '0 dB',
            style_class: 'adi2-value-label',
        });
        item._slider = slider;
        item._valueLabel = valueLabel;
        item.add_child(label);
        item.add_child(slider);
        item.add_child(valueLabel);
        return item;
    }

    _connectSignals() {
        if (!this._proxy)
            return;

        this._signalIds.push(this._proxy.connect('g-signal', this._onDBusSignal.bind(this)));
    }

    _disconnectSignals() {
        if (!this._proxy)
            return;

        for (const id of this._signalIds)
            this._proxy.disconnect(id);
        this._signalIds = [];
    }

    _call(method, params = null, callback = null) {
        if (!this._proxy)
            return;

        this._proxy.call(
            method,
            params,
            Gio.DBusCallFlags.NONE,
            -1,
            null,
            (source, res) => {
                try {
                    const result = source.call_finish(res);
                    if (callback)
                        callback(result);
                } catch (e) {
                    logError(e, `ADI-2 DAC FS: ${method} failed`);
                }
            }
        );
    }

    _refreshAll() {
        if (!this._proxy)
            return;

        this._call('GetConnectionStatus', null, result => {
            const [connected, detail] = result.deep_unpack();
            this._setConnected(connected, detail);
            if (connected)
                this._refreshValues();
        });

        // Also refresh values immediately; the device may already be connected.
        this._refreshValues();
    }

    _refreshValues() {
        this._call('GetOutput', null, result => {
            this._setOutput(unpackSingle(result));
        });
        this._call('GetVolume', null, result => {
            this._setVolume(unpackSingle(result));
        });
        this._call('GetSource', null, result => {
            this._setSource(unpackSingle(result));
        });
        this._call('GetBalance', null, result => {
            this._setBalance(unpackSingle(result));
        });
        this._call('GetBassTrebleEnabled', null, result => {
            this._setBassTrebleEnabled(unpackSingle(result));
        });
        this._call('GetBassGain', null, result => {
            this._setBassGain(unpackSingle(result));
        });
        this._call('GetTrebleGain', null, result => {
            this._setTrebleGain(unpackSingle(result));
        });
        this._call('GetLoudnessEnabled', null, result => {
            this._setLoudnessEnabled(unpackSingle(result));
        });
    }

    _onDBusSignal(_proxy, _sender, signalName, parameters) {
        const args = parameters.deep_unpack();
        switch (signalName) {
        case 'ConnectionStatusChanged':
            this._setConnected(args[0], args[1]);
            if (args[0])
                this._refreshValues();
            break;
        case 'VolumeChanged':
            this._setVolume(args[0]);
            break;
        case 'OutputChanged':
            // Every per-output control now belongs to the other output: reload them.
            this._setOutput(args[0]);
            this._refreshValues();
            break;
        case 'SourceChanged':
            this._setSource(args[0]);
            break;
        case 'BalanceChanged':
            this._setBalance(args[0]);
            break;
        case 'BassTrebleEnabledChanged':
            this._setBassTrebleEnabled(args[0]);
            break;
        case 'BassGainChanged':
            this._setBassGain(args[0]);
            break;
        case 'TrebleGainChanged':
            this._setTrebleGain(args[0]);
            break;
        case 'LoudnessEnabledChanged':
            this._setLoudnessEnabled(args[0]);
            break;
        }
    }

    _setConnected(connected, detail) {
        this._connected = connected;
        const dimOpacity = connected ? 255 : 128;

        if (connected) {
            this._statusItem.hide();
            this._panelIcon.opacity = 255;
        } else {
            this._statusItem.label.text = detail || 'Disconnected';
            this._statusItem.show();
            this._panelIcon.opacity = 128;
        }

        this._muteButton.opacity = dimOpacity;
        this._volumeSlider.opacity = dimOpacity;
        this._volumeLabel.opacity = dimOpacity;
        this._balanceSlider.opacity = dimOpacity;
        this._bassItem.opacity = dimOpacity;
        this._trebleItem.opacity = dimOpacity;
        this._bassTrebleSwitch.opacity = dimOpacity;
        this._loudnessSwitch.opacity = dimOpacity;
        for (const button of [...this._sourceButtons.values(), ...this._outputButtons.values()])
            button.opacity = dimOpacity;

        this._setControlsSensitive(connected);
    }

    _setControlsSensitive(sensitive) {
        this._muteButton.reactive = sensitive;
        this._volumeSlider.reactive = sensitive;
        this._balanceSlider.reactive = sensitive;
        this._bassItem._slider.reactive = sensitive;
        this._trebleItem._slider.reactive = sensitive;
        this._bassTrebleSwitch.setSensitive(sensitive);
        this._loudnessSwitch.setSensitive(sensitive);
        for (const button of [...this._sourceButtons.values(), ...this._outputButtons.values()])
            button.reactive = sensitive;
    }

    _setVolume(db) {
        this._updating = true;
        const clamped = clamp(db, VOL_MIN, VOL_MAX);
        this._volumeSlider.value = dbToFraction(clamped, VOL_MIN, VOL_MAX);
        this._volumeLabel.text = formatDb(clamped);
        this._volumeSlider.accessible_name = `Volume, ${clamped.toFixed(1)} decibels`;
        this._updateMuteIcon(clamped);
        this._updating = false;
    }

    _updateMuteIcon(db) {
        const muted = db <= VOL_MIN + 0.01;
        const icon = this._muteButton.child;
        if (muted) {
            icon.icon_name = 'audio-volume-muted-symbolic';
            this._muteButton.accessible_name = 'Unmute';
        } else {
            icon.icon_name = 'audio-volume-high-symbolic';
            this._muteButton.accessible_name = 'Mute';
        }
    }

    _onMuteClicked() {
        const currentDb = fractionToDb(this._volumeSlider.value, VOL_MIN, VOL_MAX);
        if (currentDb > VOL_MIN + 0.01) {
            this._muteSavedVolume = currentDb;
            this._call('SetVolume', GLib.Variant.new('(d)', [VOL_MIN]));
        } else {
            const target = this._muteSavedVolume || 0.0;
            this._call('SetVolume', GLib.Variant.new('(d)', [target]));
        }
    }

    _onVolumeChanged(slider) {
        if (this._updating)
            return;
        const db = fractionToDb(slider.value, VOL_MIN, VOL_MAX);
        this._volumeLabel.text = formatDb(db);
        this._updateMuteIcon(db);
        this._call('SetVolume', GLib.Variant.new('(d)', [db]));
    }

    _setSource(index) {
        this._updating = true;
        this._currentSource = index;
        for (const [idx, button] of this._sourceButtons) {
            const active = idx === index;
            button.checked = active;
            if (active)
                button.add_style_class_name('adi2-source-button-active');
            else
                button.remove_style_class_name('adi2-source-button-active');
        }
        this._updating = false;
    }

    _onSourceClicked(index) {
        if (this._updating)
            return;
        if (this._currentSource === index) {
            // Clicked the already-active source; re-apply visual state.
            const button = this._sourceButtons.get(index);
            if (button)
                button.checked = true;
            return;
        }
        this._call('SetSource', GLib.Variant.new('(u)', [index]));
    }

    _setOutput(index) {
        this._updating = true;
        this._currentOutput = index;
        for (const [idx, button] of this._outputButtons) {
            const active = idx === index;
            button.checked = active;
            if (active)
                button.add_style_class_name('adi2-source-button-active');
            else
                button.remove_style_class_name('adi2-source-button-active');
        }
        this._updating = false;
    }

    _onOutputClicked(index) {
        if (this._updating)
            return;
        // Keep the active button checked until the device confirms the switch
        // (OutputChanged); a click on the active output changes nothing.
        this._setOutput(this._currentOutput);
        if (index !== this._currentOutput)
            this._call('SetOutput', GLib.Variant.new('(u)', [index]));
    }

    _setBalance(value) {
        this._updating = true;
        const clamped = clamp(value, BALANCE_MIN, BALANCE_MAX);
        this._balanceSlider.value = dbToFraction(clamped, BALANCE_MIN, BALANCE_MAX);
        let text;
        if (Math.abs(clamped) < 0.01)
            text = 'Balance, centered';
        else if (clamped > 0)
            text = `Balance, ${clamped.toFixed(2)} right`;
        else
            text = `Balance, ${Math.abs(clamped).toFixed(2)} left`;
        this._balanceSlider.accessible_name = text;
        this._updating = false;
    }

    _onBalanceChanged(slider) {
        if (this._updating)
            return;
        const value = fractionToDb(slider.value, BALANCE_MIN, BALANCE_MAX);
        let text;
        if (Math.abs(value) < 0.01)
            text = 'Balance, centered';
        else if (value > 0)
            text = `Balance, ${value.toFixed(2)} right`;
        else
            text = `Balance, ${Math.abs(value).toFixed(2)} left`;
        this._balanceSlider.accessible_name = text;
        this._call('SetBalance', GLib.Variant.new('(d)', [value]));
    }

    _setBassTrebleEnabled(enabled) {
        this._updating = true;
        this._bassTrebleSwitch.setToggleState(enabled);
        if (enabled) {
            this._bassItem.show();
            this._trebleItem.show();
        } else {
            this._bassItem.hide();
            this._trebleItem.hide();
        }
        this._bassTrebleSwitch.accessible_name = `Bass and treble, ${enabled ? 'on' : 'off'}`;
        this._updating = false;
    }

    _onBassTrebleToggled(_item, state) {
        if (this._updating)
            return;
        this._call('SetBassTrebleEnabled', GLib.Variant.new('(b)', [state]));
    }

    _setBassGain(db) {
        this._setGain(this._bassItem, db, 'Bass gain');
    }

    _setTrebleGain(db) {
        this._setGain(this._trebleItem, db, 'Treble gain');
    }

    _setGain(row, db, name) {
        this._updating = true;
        const clamped = clamp(db, GAIN_MIN, GAIN_MAX);
        row._slider.value = dbToFraction(clamped, GAIN_MIN, GAIN_MAX);
        row._valueLabel.text = `${clamped >= 0 ? '+' : ''}${clamped.toFixed(0)} dB`;
        const sign = clamped >= 0 ? 'plus' : 'minus';
        row._slider.accessible_name = `${name}, ${sign} ${Math.abs(clamped).toFixed(0)} decibels`;
        this._updating = false;
    }

    _onGainChanged(slider, min, max, label, methodName) {
        if (this._updating)
            return;
        const db = fractionToDb(slider.value, min, max);
        label.text = `${db >= 0 ? '+' : ''}${db.toFixed(0)} dB`;
        this._call(methodName, GLib.Variant.new('(d)', [db]));
    }

    _setLoudnessEnabled(enabled) {
        this._updating = true;
        this._loudnessSwitch.setToggleState(enabled);
        this._loudnessSwitch.accessible_name = `Loudness, ${enabled ? 'on' : 'off'}`;
        this._updating = false;
    }

    _onLoudnessToggled(_item, state) {
        if (this._updating)
            return;
        this._call('SetLoudnessEnabled', GLib.Variant.new('(b)', [state]));
    }
}
