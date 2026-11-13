import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

// Roblox itself: installed version, updates, repair and (on Linux) the
// private MacOBlox engine that runs it.
ColumnLayout {
    id: view
    required property var app
    readonly property var rt: app.rt
    readonly property var latest: app.state.clientLatest || ({})
    readonly property var engine: app.state.engineRelease || ({})
    readonly property bool checking: (app.state.busy || []).indexOf("clientCheck") >= 0
                                     || (app.state.busy || []).indexOf("engineCheck") >= 0
    readonly property bool engineUpdate: app.linux && rt.installed === true && !!engine.tag_name
                                         && !!rt.version && rt.version !== engine.tag_name
    spacing: 18

    function mb(n) {
        return Math.round((n || 0) / 1000000) + " MB";
    }

    XCard {
        Layout.fillWidth: true
        padding: 22
        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 44
                radius: Theme.radiusSmall + 2
                color: app.clientReady ? Qt.alpha(Theme.primary, 0.16) : Theme.subtle
                XIcon {
                    anchors.centerIn: parent
                    name: app.clientReady ? "circle-check" : "download"
                    size: 20
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                XLabel {
                    objectName: "robloxVersion"
                    text: app.clientReady ? "Roblox " + (rt.clientVersion || "") : "Roblox isn't installed"
                    color: Theme.fg
                    font.pixelSize: Theme.textTitle
                    font.weight: Font.DemiBold
                }
                XLabel {
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: {
                        if (app.operating)
                            return "Working…";
                        if (view.checking)
                            return "Checking with Roblox…";
                        if (!view.latest.upload)
                            return "Couldn't reach Roblox's version service.";
                        if (!app.clientReady)
                            return "Latest version: " + view.latest.version;
                        return app.state.updateAvailable ? "Version " + view.latest.version + " is available." : "Up to date.";
                    }
                }
            }
            XButton {
                text: "Check now"
                iconName: "refresh-cw"
                quiet: true
                busy: view.checking
                enabled: !app.operating
                onClicked: app.send("runtimeRefresh")
            }
            XButton {
                objectName: "robloxPrimary"
                visible: !app.operating && (!app.clientReady || app.state.updateAvailable)
                text: app.clientReady ? "Update now" : "Install Roblox"
                iconName: "download"
                primary: true
                onClicked: app.installRoblox()
            }
        }
        ProgressPanel {
            app: view.app
            visible: app.operating
            Layout.fillWidth: true
        }
        XLabel {
            visible: app.failed && !app.operating
            Layout.fillWidth: true
            color: Theme.danger
            font.pixelSize: Theme.textSmall
            text: ((app.state.runtimeProgress || {}).detail || "") + (app.clientReady ? " The installed version still works." : "")
            maximumLineCount: 4
            elide: Text.ElideRight
        }
        Divider {}
        SettingRow {
            title: "Update automatically"
            description: app.linux
                         ? "Checks when XylarBlox starts and before you play, then updates Roblox inside MacOBlox."
                         : "Checks when XylarBlox starts and before you play. The download is verified before the new version replaces the old one."
            XSwitch {
                objectName: "autoUpdate"
                checked: app.cfg.autoUpdate !== false
                onToggled: app.send("settings", {autoUpdate: checked})
            }
        }
        Divider { visible: app.clientReady }
        SettingRow {
            visible: app.clientReady
            title: "Repair"
            description: app.linux ? "Downloads Roblox again into MacOBlox. Your sign-in is kept."
                                   : "Downloads the current version again from Roblox and replaces the installed files."
            XButton {
                text: "Reinstall"
                iconName: "wrench"
                compact: true
                enabled: app.clientReady && !app.operating
                onClicked: app.linux ? app.send("runtimeClientInstall")
                                     : app.confirm({
                                                       heading: "Reinstall Roblox?",
                                                       text: "XylarBlox downloads Roblox " + (view.latest.version || "") + " again and replaces the installed files. Your Roblox settings are kept.",
                                                       confirmText: "Reinstall",
                                                       icon: "wrench",
                                                       action: "runtimeClientInstall",
                                                       payload: {repair: true}
                                                   })
            }
        }
        Divider { visible: app.clientReady }
        SettingRow {
            visible: app.clientReady
            title: "Files"
            description: rt.clientDirectory || ""
            XButton {
                text: "Copy path"
                iconName: "copy"
                compact: true
                quiet: true
                visible: !!rt.clientDirectory
                onClicked: Backend.copy(rt.clientDirectory)
            }
        }
    }

    // Linux: the private Darling engine.
    XCard {
        visible: app.linux
        Layout.fillWidth: true
        padding: 22
        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 44
                radius: Theme.radiusSmall + 2
                color: Theme.subtle
                XIcon {
                    anchors.centerIn: parent
                    name: "cpu"
                    size: 20
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                XLabel {
                    text: "MacOBlox engine" + (rt.version ? " " + rt.version : "")
                    color: Theme.fg
                    font.pixelSize: Theme.textTitle
                    font.weight: Font.DemiBold
                }
                XLabel {
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: rt.installed !== true
                          ? (view.engine.tag_name ? "Not installed. Latest release: " + view.engine.tag_name + "." : "Not installed.")
                          : view.engineUpdate ? view.engine.tag_name + " is available." : "Runs Roblox's macOS client with Darling, privately inside XylarBlox."
                }
            }
            XButton {
                visible: view.engineUpdate && !app.operating
                text: "Update engine"
                iconName: "download"
                primary: true
                onClicked: app.confirmEngineUpdate()
            }
            XButton {
                visible: !!view.engine.tag_name
                text: "Release notes"
                iconName: "external-link"
                quiet: true
                compact: true
                onClicked: app.send("runtimeReleasePage")
            }
        }
        XLabel {
            Layout.fillWidth: true
            font.pixelSize: Theme.textSmall
            text: "MacOBlox can't open a specific game or server yet; Roblox starts on its home screen. Source: github.com/narezy/MacOBlox"
        }
        Divider { visible: rt.installed === true }
        SettingRow {
            visible: rt.installed === true
            title: "Remove engine"
            description: "Removes MacOBlox and its private Flatpak runtime. Roblox's files and your sign-ins are kept."
            XButton {
                text: "Remove"
                iconName: "trash-2"
                compact: true
                danger: true
                enabled: !app.operating
                onClicked: app.confirm({
                                           heading: "Remove MacOBlox?",
                                           text: "Roblox can't start until you install the engine again. Your sign-ins and Roblox files stay in XylarBlox's folder.",
                                           confirmText: "Remove",
                                           danger: true,
                                           action: "runtimeRemove",
                                           payload: {confirmed: true}
                                       })
            }
        }
    }

    // Leftovers from earlier setups. Each action is shown only when there is
    // something XylarBlox can prove it owns or copy from.
    XCard {
        visible: app.linux && (rt.importAvailable === true || rt.legacyOwned === true || rt.migrationRequired === true)
        Layout.fillWidth: true
        padding: 22
        XLabel {
            text: "Previous MacOBlox installation"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        SettingRow {
            visible: rt.importAvailable === true
            title: "Copy Roblox from it"
            description: "Skips the download by copying the Roblox files you already have. Your old installation isn't changed."
                         + (rt.installed === true ? "" : " Install the engine first.")
            XButton {
                text: "Copy"
                iconName: "copy"
                compact: true
                enabled: rt.installed === true && !app.operating
                onClicked: app.send("runtimeClientImport", {confirmed: true})
            }
        }
        SettingRow {
            visible: rt.legacyOwned === true
            title: "Remove the old app"
            description: "XylarBlox installed it earlier and can remove it safely. Nothing else in your Flatpak setup is touched."
            XButton {
                text: "Remove"
                iconName: "trash-2"
                compact: true
                danger: true
                enabled: !app.operating
                onClicked: app.confirm({
                                           heading: "Remove the previous MacOBlox app?",
                                           text: "Only the copy XylarBlox installed before is removed. The private engine used now isn't affected.",
                                           confirmText: "Remove",
                                           danger: true,
                                           action: "runtimeLegacyRemove",
                                           payload: {confirmed: true}
                                       })
            }
        }
    }
    XCard {
        visible: (rt.cordialLeftover || 0) > 0
        Layout.fillWidth: true
        padding: 22
        SettingRow {
            title: "Old Cordial files"
            description: "XylarBlox no longer uses Cordial. " + view.mb(rt.cordialLeftover) + " from the earlier version can be removed."
            XButton {
                objectName: "cordialCleanup"
                text: "Remove"
                iconName: "trash-2"
                compact: true
                danger: true
                enabled: !app.operating
                onClicked: app.confirm({
                                           heading: "Remove old Cordial files?",
                                           text: "Deletes the Cordial copy XylarBlox installed earlier (" + view.mb(rt.cordialLeftover) + "). This can't be undone.",
                                           confirmText: "Remove",
                                           danger: true,
                                           action: "runtimeCordialCleanup",
                                           payload: {confirmed: true}
                                       })
            }
        }
    }
}
