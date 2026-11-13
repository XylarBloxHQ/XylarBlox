import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "."

Item {
    id: host
    required property var app
    property var cfg: app.cfg
    property var state: app.state
    function openGame() {
        gameDialog.open();
    }
    function confirmStop(pid) {
        stopDialog.pid = pid;
        stopDialog.open();
    }
    function confirmApply() {
        applyDialog.open();
    }
    function confirmRollback() {
        rollbackDialog.open();
    }
    function confirmSettingsRestore() {
        settingsRollbackDialog.open();
    }
    function confirmExit() {
        exitDialog.open();
    }
    function confirmDependencies() {
        dependencyDialog.open();
    }
    function confirmSetup() {
        setupDialog.mode = "setup";
        setupDialog.open();
    }
    function confirmEngineUpdate() {
        setupDialog.mode = "engine";
        setupDialog.open();
    }
    // Generic confirmation: {heading, text, confirmText, danger, action, payload}
    function confirm(o) {
        generic.options = o;
        generic.open();
    }
    function pick(save) {
        if (save)
            saveFile.open();
        else
            openFile.open();
    }
    function mb(n) {
        return Math.round((n || 0) / 1000000) + " MB";
    }
    Component.onCompleted: {
        if (!cfg.setup && !app.state.error)
            welcome.open();
        app.send("runtimeRefresh");
    }

    XDialog {
        id: welcome
        objectName: "welcomeDialog"
        heading: "Welcome to XylarBlox"
        confirmText: app.clientReady ? "Get started" : "Install Roblox"
        confirmIcon: app.clientReady ? "arrow-right" : "download"
        cancelText: "Later"
        closePolicy: Popup.NoAutoClose
        onConfirmed: {
            app.send("setup");
            if (!app.clientReady)
                app.installRoblox();
        }
        onRejected: app.send("setup")
        Image {
            source: Theme.dark ? "qrc:/assets/XylarBloxWHITE.png" : "qrc:/assets/XylarBloxDARK.png"
            Layout.preferredWidth: 56
            Layout.preferredHeight: 56
            fillMode: Image.PreserveAspectFit
            sourceSize.width: 128
        }
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: app.linux
                  ? "On Linux, XylarBlox runs Roblox's macOS client through MacOBlox (Darling). Both live inside XylarBlox's own folder, so nothing else on your system is changed."
                  : "XylarBlox downloads Roblox directly from Roblox into its own folder, checks the download and Roblox's signature, and keeps it up to date for you."
        }
        XLabel {
            Layout.fillWidth: true
            text: "You sign in inside Roblox. XylarBlox never asks for your password."
        }
    }

    XDialog {
        id: setupDialog
        property string mode: "setup"
        readonly property var release: app.state.engineRelease || ({})
        readonly property var asset: (release.assets || [])[0] || ({})
        objectName: "setupDialog"
        heading: mode === "setup" ? "Install Roblox" : "Update MacOBlox"
        confirmText: mode === "setup" ? "Install" : "Update engine"
        confirmIcon: "download"
        onConfirmed: app.send(mode === "setup" ? "runtimeSetup" : "runtimeInstall", {
                                  version: release.tag_name || "",
                                  confirmed: true
                              })
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: setupDialog.mode === "setup" ? "XylarBlox will download and set up:" : "XylarBlox will download and install:"
        }
        XCard {
            Layout.fillWidth: true
            padding: 14
            color: Qt.alpha(Theme.subtle, 0.5)
            RowLayout {
                Layout.fillWidth: true
                XIcon { name: "cpu"; size: 18 }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    XLabel {
                        text: "MacOBlox engine " + (setupDialog.release.tag_name || "")
                        color: Theme.fg
                        font.weight: Font.DemiBold
                    }
                    XLabel {
                        Layout.fillWidth: true
                        font.pixelSize: Theme.textSmall
                        text: host.mb(setupDialog.asset.size) + " from github.com/narezy/MacOBlox, plus the signed GNOME runtime it needs from Flathub. SHA-256 is checked before anything runs."
                    }
                }
            }
            RowLayout {
                visible: setupDialog.mode === "setup"
                Layout.fillWidth: true
                XIcon { name: "play"; size: 18 }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    XLabel {
                        text: "Roblox for macOS" + ((app.state.clientLatest || {}).version ? " " + app.state.clientLatest.version : "")
                        color: Theme.fg
                        font.weight: Font.DemiBold
                    }
                    XLabel {
                        Layout.fillWidth: true
                        font.pixelSize: Theme.textSmall
                        text: "About 160 MB, directly from Roblox."
                    }
                }
            }
        }
        XLabel {
            Layout.fillWidth: true
            font.pixelSize: Theme.textSmall
            text: "Everything goes into XylarBlox's private folder with its own Flatpak installation. Your regular Flatpak apps are not touched."
        }
    }

    XDialog {
        id: dependencyDialog
        heading: "Flatpak is needed"
        confirmText: "Install Flatpak"
        confirmIcon: "download"
        showConfirm: !!(app.state.runtimeDependencies || {}).canInstall
        onConfirmed: app.send("runtimeDependencies", {confirmed: true})
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "MacOBlox is distributed as a Flatpak bundle. XylarBlox will run this command, and your system will ask for your administrator password:"
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: cmd.implicitHeight + 20
            radius: Theme.radiusSmall
            color: Theme.dark ? Qt.darker(Theme.panel, 1.25) : Theme.bg
            XLabel {
                id: cmd
                x: 12
                y: 10
                width: parent.width - 24
                text: (app.state.runtimeDependencies || {}).installCommand || "Your distribution isn't recognised. Install Flatpak with your package manager, then return here."
                color: Theme.fg
                font.family: Theme.monoFamily
                font.pixelSize: 12
                wrapMode: Text.WrapAnywhere
            }
        }
    }

    XDialog {
        id: generic
        property var options: ({})
        heading: options.heading || ""
        confirmText: options.confirmText || "Continue"
        confirmIcon: options.icon || (options.danger ? "trash-2" : "check")
        danger: options.danger === true
        onConfirmed: app.send(options.action, options.payload || {})
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: generic.options.text || ""
        }
    }

    XDialog {
        id: exitDialog
        heading: "Stop and quit?"
        confirmText: "Stop and quit"
        confirmIcon: "x"
        danger: true
        onConfirmed: app.cancelAndClose()
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "Roblox is still being installed or updated. Quitting stops it; the version you already had stays installed."
        }
    }

    XDialog {
        id: gameDialog
        readonly property var game: app.state.selectedGame || ({})
        heading: ""
        showConfirm: false
        cancelText: "Close"
        width: Math.min(720, app.width - 80)
        height: Math.min(app.height - 80, 640)
        ScrollView {
            id: gameScroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth
            ColumnLayout {
                width: gameScroll.availableWidth
                spacing: 16
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 18
                    Rectangle {
                        Layout.preferredWidth: 120
                        Layout.preferredHeight: 120
                        radius: Theme.radius
                        color: Theme.subtle
                        clip: true
                        Image {
                            anchors.fill: parent
                            source: gameDialog.game.image || ""
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        XLabel {
                            text: gameDialog.game.name || ""
                            color: Theme.fg
                            font.pixelSize: 20
                            font.weight: Font.Bold
                            Layout.fillWidth: true
                        }
                        XLabel {
                            text: gameDialog.game.creator ? "By " + gameDialog.game.creator : ""
                        }
                        RowLayout {
                            spacing: 8
                            Layout.topMargin: 6
                            XButton {
                                text: app.linux ? "Open Roblox" : "Play"
                                iconName: "play"
                                primary: true
                                enabled: app.canPlay
                                onClicked: app.play(gameDialog.game.placeId)
                            }
                            XButton {
                                text: app.isFavorite(gameDialog.game.placeId) ? "Favorited" : "Favorite"
                                iconName: "star"
                                onClicked: app.send("favorite", {id: gameDialog.game.placeId})
                            }
                            XButton {
                                text: "Remove"
                                iconName: "trash-2"
                                quiet: true
                                onClicked: {
                                    app.send("unsaveGame", {id: gameDialog.game.placeId});
                                    gameDialog.close();
                                }
                            }
                        }
                    }
                }
                XLabel {
                    visible: !app.canPlay && !app.operating
                    text: "Install Roblox from Home to play."
                    font.pixelSize: Theme.textSmall
                }
                XLabel {
                    visible: app.linux
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: "On Linux, MacOBlox can't open a specific experience or server. Roblox opens on its home screen; search for this experience there."
                }
                XLabel {
                    text: gameDialog.game.description || ""
                    Layout.fillWidth: true
                    maximumLineCount: 8
                    elide: Text.ElideRight
                }
                Divider {}
                RowLayout {
                    visible: !app.linux
                    Layout.fillWidth: true
                    Heading {
                        text: "Servers"
                        Layout.fillWidth: true
                    }
                    XButton {
                        text: (app.state.busy || []).some(function (b) { return b.indexOf("servers:") === 0; }) ? "Loading…" : "Find servers"
                        iconName: "refresh-cw"
                        compact: true
                        onClicked: app.send("servers")
                    }
                }
                XLabel {
                    visible: !app.linux
                    text: "Public servers reported by Roblox, lowest ping first."
                    font.pixelSize: Theme.textSmall
                }
                Repeater {
                    model: app.linux ? [] : (app.state.servers || [])
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 12
                        XLabel {
                            text: modelData.playing + " / " + modelData.maxPlayers + " players"
                            color: Theme.fg
                            Layout.fillWidth: true
                        }
                        XLabel {
                            text: modelData.ping !== null && modelData.ping !== undefined ? modelData.ping + " ms" : "Ping unknown"
                        }
                        XButton {
                            text: "Join"
                            compact: true
                            enabled: app.canPlay
                            onClicked: app.send("launch", {
                                                    place: gameDialog.game.placeId,
                                                    server: modelData.id
                                                })
                        }
                    }
                }
            }
        }
    }
    XDialog {
        id: applyDialog
        heading: "Apply settings to Roblox?"
        confirmText: "Apply"
        onConfirmed: app.send("applyFlags")
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "These values will be written to Roblox's ClientAppSettings.json. The original file is backed up first, so you can restore it any time."
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: flagsText.implicitHeight + 20
            radius: Theme.radiusSmall
            color: Theme.dark ? Qt.darker(Theme.panel, 1.25) : Theme.bg
            XLabel {
                id: flagsText
                x: 12
                y: 10
                width: parent.width - 24
                text: JSON.stringify(cfg.flags || {}, null, 2)
                color: Theme.fg
                font.family: Theme.monoFamily
                font.pixelSize: 12
            }
        }
        XLabel {
            Layout.fillWidth: true
            font.pixelSize: Theme.textSmall
            text: app.state.target || ""
            wrapMode: Text.WrapAnywhere
        }
    }
    XDialog {
        id: rollbackDialog
        heading: "Restore Roblox's original settings?"
        confirmText: "Restore"
        confirmIcon: "rotate-ccw"
        onConfirmed: app.send("rollbackFlags")
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "Roblox's settings file goes back to how it was before XylarBlox first changed it."
        }
    }
    XDialog {
        id: settingsRollbackDialog
        heading: "Restore previous launcher settings?"
        confirmText: "Restore"
        confirmIcon: "rotate-ccw"
        onConfirmed: app.send("restoreSettings")
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "XylarBlox's own settings go back to the last saved backup. Your Roblox installation isn't affected."
        }
    }
    XDialog {
        id: stopDialog
        property double pid: 0
        heading: "Stop Roblox?"
        confirmText: "Stop"
        confirmIcon: "x"
        danger: true
        onConfirmed: app.send("stop", {pid: pid})
        XLabel {
            Layout.fillWidth: true
            color: Theme.fg
            text: "Roblox closes immediately. If you're in a game, you'll leave it."
        }
    }
    FileDialog {
        id: openFile
        title: app.fileOperation === "benchmarkPath" ? "Choose frame-time CSV" : "Choose JSON file"
        nameFilters: app.fileOperation === "benchmarkPath" ? ["Frame-time CSV (*.csv)", "All files (*)"] :
                                                             ["JSON files (*.json)", "All files (*)"]
        onAccepted: {
            var p = app.pathOf(selectedFile);
            if (app.fileOperation === "benchmarkPath" || app.fileOperation === "settingsTarget")
                app.filePicked(app.fileOperation, p);
            else
                app.send(app.fileOperation, {path: p});
        }
    }
    FileDialog {
        id: saveFile
        title: "Export"
        fileMode: FileDialog.SaveFile
        nameFilters: ["JSON files (*.json)"]
        defaultSuffix: "json"
        onAccepted: app.send(app.fileOperation, {path: app.pathOf(selectedFile)})
    }
}
