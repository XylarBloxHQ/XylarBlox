import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var latest: app.state.clientLatest || ({})
    readonly property var rt: app.rt
    readonly property bool checking: (app.state.busy || []).indexOf("clientCheck") >= 0
    readonly property bool needsFlatpak: app.linux && !(app.state.runtimeDependencies || {}).flatpak && !app.engineReady
    readonly property var gameList: app.games()
    readonly property var account: app.selectedAccount()
    // A running session, or the latest one when it failed (its log explains why).
    readonly property var launchSession: {
        var all = app.state.instances || [];
        var running = all.find(function (s) { return s.active; });
        if (running)
            return running;
        return all.length > 0 && !!all[0].error ? all[0] : null;
    }
    readonly property bool launching: !!launchSession && launchSession.active
    readonly property int columns: Math.max(2, Math.floor((width + 16) / (184 + 16)))
    readonly property real tileWidth: (width - 16 * (columns - 1)) / columns
    spacing: 20

    function status() {
        if (app.operating)
            return app.clientReady ? "Updating Roblox. You can keep browsing." : "Installing Roblox. You can keep browsing.";
        if (app.failed && !app.clientReady)
            return (app.state.runtimeProgress || {}).detail || "Setup didn't finish.";
        if (!app.clientReady)
            return view.needsFlatpak ? "Flatpak is needed first. You'll see the exact command before anything runs."
                                     : "Set up your client to get started.";
        var parts = ["Version " + (view.rt.clientVersion || "")];
        if (app.state.updateAvailable)
            parts.push("update to " + view.latest.version + " available");
        else if (view.checking)
            parts.push("checking for updates…");
        else if (view.latest.upload)
            parts.push("up to date");
        return parts.join(" · ");
    }

    // Banner
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 242
        radius: Theme.radius + 2
        color: Theme.hero
        clip: true
        Image {
            source: "qrc:/assets/XylarBloxWHITE.png"
            width: 300
            height: 300
            x: parent.width - 290
            y: -20
            fillMode: Image.PreserveAspectFit
            sourceSize.width: 600
            opacity: Theme.dark ? 0.1 : 0.16
            smooth: true
        }
        ColumnLayout {
            x: 28
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 360
            spacing: 0
            Text {
                text: "YOUR WORLD. YOUR WAY."
                color: Theme.accent
                font.family: Theme.fontFamily
                font.pixelSize: 11
                font.weight: Font.DemiBold
                font.letterSpacing: 2
            }
            Text {
                Layout.topMargin: 14
                Layout.fillWidth: true
                text: "A new way\nto play Roblox."
                color: Theme.fg
                font.family: Theme.fontFamily
                font.pixelSize: 34
                font.weight: Font.Bold
                lineHeight: 1.1
                wrapMode: Text.WordWrap
            }
            RowLayout {
                Layout.topMargin: 16
                spacing: 10
                XIcon { name: "monitor"; size: 16 }
                XLabel {
                    text: "Your client, library and settings in one place."
                    color: Theme.fg
                }
            }
        }
    }

    // Roblox
    XCard {
        Layout.fillWidth: true
        padding: 22
        spacing: 16
        RowLayout {
            Layout.fillWidth: true
            spacing: 18
            Rectangle {
                Layout.preferredWidth: 52
                Layout.preferredHeight: 52
                radius: Theme.radius
                color: app.clientReady ? Qt.alpha(Theme.primary, 0.16) : Theme.subtle
                XIcon {
                    anchors.centerIn: parent
                    name: app.failed && !app.clientReady ? "circle-alert" : "play"
                    size: 22
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6
                XLabel {
                    objectName: "homeHeadline"
                    text: "Roblox"
                    color: Theme.fg
                    font.pixelSize: 19
                    font.weight: Font.Bold
                }
                XLabel {
                    text: view.status()
                    color: app.failed && !app.clientReady ? Theme.danger : Theme.muted
                    Layout.fillWidth: true
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }
            }
            XButton {
                objectName: "homeLaunch"
                visible: !app.operating
                iconOnly: true
                primary: true
                implicitHeight: 44
                busy: view.launching && (view.launchSession.step || 0) < (view.launchSession.steps || 0)
                text: app.clientReady ? (app.linux ? "Open Roblox" : "Play") : app.failed ? "Try again" : "Install Roblox"
                iconName: app.clientReady ? "play" : app.failed ? "refresh-cw" : "download"
                enabled: !view.launching && (app.clientReady || !app.linux || !!app.state.engineRelease || app.engineReady || view.needsFlatpak)
                onClicked: app.clientReady ? app.send("openRuntime") : app.installRoblox()
            }
        }
        ProgressPanel {
            app: view.app
            visible: app.operating
            Layout.fillWidth: true
        }
        LaunchPanel {
            objectName: "launchPanel"
            app: view.app
            session: view.launchSession
            visible: !!view.launchSession && !app.operating
            Layout.fillWidth: true
        }
        XLabel {
            visible: app.failed && app.clientReady && !app.operating
            text: "Last update didn't finish: " + ((app.state.runtimeProgress || {}).detail || "") + " The installed version still works."
            color: Theme.danger
            font.pixelSize: Theme.textSmall
            Layout.fillWidth: true
            maximumLineCount: 3
            elide: Text.ElideRight
        }
        XLabel {
            visible: app.linux && app.clientReady && !app.operating
            text: "MacOBlox opens Roblox's home screen; choose an experience there."
            font.pixelSize: Theme.textSmall
            Layout.fillWidth: true
        }
        XLabel {
            visible: app.linux && !app.clientReady && !app.operating && !app.state.engineRelease && !view.needsFlatpak
            text: (app.state.busy || []).indexOf("engineCheck") >= 0 ? "Looking up the latest MacOBlox release…"
                                                                    : "Couldn't reach GitHub to find the MacOBlox release. Check your connection and refresh in Settings."
            font.pixelSize: Theme.textSmall
            Layout.fillWidth: true
        }
    }

    // Library and account
    RowLayout {
        Layout.fillWidth: true
        spacing: 16
        Repeater {
            model: [
                {t: "Your library", i: "library-big", p: 2,
                 d: (app.cfg.games || []).length === 1 ? "1 saved experience" : (app.cfg.games || []).length + " saved experiences"},
                {t: "Your account", i: "users", p: 3,
                 d: view.account ? view.account.displayName + " · @" + view.account.username : "Add your Roblox profile"}
            ]
            delegate: XCard {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                padding: 20
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14
                    XIcon { name: modelData.i; size: 22 }
                    ColumnLayout {
                        spacing: 4
                        XLabel {
                            text: modelData.t
                            color: Theme.fg
                            font.weight: Font.DemiBold
                        }
                        XLabel {
                            text: modelData.d
                            font.pixelSize: Theme.textSmall
                            elide: Text.ElideRight
                            maximumLineCount: 1
                        }
                    }
                    XButton {
                        iconOnly: true
                        compact: true
                        iconName: modelData.i
                        text: "Open " + modelData.t.toLowerCase()
                        onClicked: app.nav(modelData.p)
                    }
                    Item { Layout.fillWidth: true }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 10
        Heading {
            text: "Your experiences"
            Layout.fillWidth: true
            font.pixelSize: 19
        }
        XButton {
            iconOnly: true
            iconName: "library-big"
            text: "Open library"
            onClicked: app.nav(2)
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 16
        visible: view.gameList.length > 0
        Repeater {
            model: view.gameList.slice(0, view.columns * 2)
            delegate: GameCard {
                required property var modelData
                app: view.app
                game: modelData
                width: view.tileWidth
            }
        }
    }
    XCard {
        visible: view.gameList.length === 0
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 18
            XIcon { name: "compass"; size: 24 }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6
                XLabel {
                    text: "Find your next experience"
                    color: Theme.fg
                    font.weight: Font.DemiBold
                }
                XLabel {
                    text: "Add a Roblox game link to keep it in your library."
                    font.pixelSize: Theme.textSmall
                    Layout.fillWidth: true
                }
            }
            XButton {
                objectName: "homeDiscover"
                iconOnly: true
                iconName: "search"
                text: "Find an experience"
                implicitHeight: 44
                onClicked: app.nav(1)
            }
        }
    }
}
