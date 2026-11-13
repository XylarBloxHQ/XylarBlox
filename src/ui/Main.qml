import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "."
import "pages"

ApplicationWindow {
    id: root
    objectName: "xylarWindow"
    width: 1240
    height: 820
    minimumWidth: 1000
    minimumHeight: 680
    visible: true
    title: "XylarBlox"
    color: Theme.bg
    property var state: Backend.state
    property var cfg: state.config || ({})
    property int page: 0
    property int settingsSection: 0
    readonly property int pageCount: 7
    readonly property int settingsCount: 6
    readonly property var pageNames: ["Home", "Discover", "Library", "Accounts", "Marketplace", "Settings", "Diagnostics"]
    readonly property var pageSubs: ["", "Look up any experience by its link and save it to your library.",
        "Everything you've saved, favorited or played recently.",
        state.os === "linux" ? "Saved Roblox profiles. Each one keeps its own sign-in." : "Saved Roblox profiles.",
        "Search Roblox's avatar catalog. Purchases happen on Roblox.", "", "Information to help when something goes wrong."]
    // Kept for pages that still read colors through the window.
    property color fg: Theme.fg
    property color muted: Theme.muted
    property color bg: Theme.bg
    property color panel: Theme.panel
    property color edge: Theme.edge
    property color accent: Theme.accent
    property bool dark: Theme.dark

    readonly property bool linux: state.os === "linux"
    readonly property var rt: state.runtime || ({})
    readonly property bool operating: (state.busy || []).indexOf("runtimeAction") >= 0
    readonly property bool engineReady: !linux || rt.installed === true
    readonly property bool clientReady: state.clientReady === true
    readonly property bool canPlay: clientReady && !operating
    readonly property bool failed: (state.runtimeProgress || {}).stage === "Failed"
    property bool closingAfterCancel: false
    property string fileOperation: ""
    signal filePicked(string operation, string path)

    font.family: Theme.fontFamily
    palette.window: Theme.bg
    palette.windowText: Theme.fg
    palette.base: Theme.panel
    palette.text: Theme.fg
    palette.button: Theme.subtle
    palette.buttonText: Theme.fg
    palette.highlight: Theme.accent
    palette.highlightedText: Theme.primaryText
    palette.mid: Theme.edge
    palette.dark: Theme.edge
    palette.light: Theme.panel
    palette.placeholderText: Theme.muted
    palette.toolTipBase: Theme.panel
    palette.toolTipText: Theme.fg

    onClosing: function (event) {
        if (root.operating) {
            event.accepted = false;
            dialogs.confirmExit();
        }
    }
    function cancelAndClose() {
        closingAfterCancel = true;
        send("runtimeCancel");
    }
    Connections {
        target: Backend
        function onChanged() {
            if (root.closingAfterCancel && !root.operating)
                root.close();
        }
    }
    onPageChanged: {
        mainScroll.contentItem.contentY = 0;
        Backend.watchDiagnostics(page === 6);
        if (Theme.motion)
            fade.restart();
    }
    onSettingsSectionChanged: mainScroll.contentItem.contentY = 0
    NumberAnimation {
        id: fade
        target: mainBody
        property: "opacity"
        from: 0.6
        to: 1
        duration: 140
        easing.type: Easing.OutCubic
    }
    function send(action, payload) {
        Backend.send(action, JSON.stringify(payload || {}));
    }
    function nav(n) {
        page = n;
    }
    function openSettings(section) {
        settingsSection = section;
        page = 5;
    }
    function destination(name) {
        send("open", {destination: name});
    }
    function pathOf(url) {
        return Backend.localFile(url.toString());
    }
    function pick(operation, save) {
        fileOperation = operation;
        dialogs.pick(save);
    }
    function selectedAccount() {
        return (cfg.accounts || []).find(function (a) {
            return a.id === cfg.activeAccount;
        });
    }
    function showGame(id) {
        send("selectGame", {id: id});
        dialogs.openGame();
    }
    function openGame() {
        dialogs.openGame();
    }
    function play(placeId) {
        send("launch", {place: placeId});
    }
    // One entry point for "Install Roblox" everywhere in the app.
    function installRoblox() {
        if (!linux || rt.installed === true) {
            send("runtimeClientInstall");
        } else if (!(state.runtimeDependencies || {}).flatpak) {
            dialogs.confirmDependencies();
        } else {
            dialogs.confirmSetup();
        }
    }
    function confirmEngineUpdate() {
        dialogs.confirmEngineUpdate();
    }
    function confirmStop(pid) {
        dialogs.confirmStop(pid);
    }
    function confirmApply() {
        dialogs.confirmApply();
    }
    function confirmRollback() {
        dialogs.confirmRollback();
    }
    function confirmSettingsRestore() {
        dialogs.confirmSettingsRestore();
    }
    function confirm(options) {
        dialogs.confirm(options);
    }
    function isFavorite(id) {
        return (cfg.favorites || []).indexOf(id) >= 0;
    }
    function fmt(n) {
        return Number(n || 0).toLocaleString(Qt.locale(), "f", 0);
    }
    function games() {
        // Recently played first, then the rest of the library.
        var all = cfg.games || [];
        var recent = (cfg.recent || []).map(function (id) {
            return all.find(function (g) { return g.placeId === id; });
        }).filter(function (g) { return g !== undefined; });
        return recent.concat(all.filter(function (g) { return recent.indexOf(g) < 0; }));
    }

    Image {
        anchors.fill: parent
        source: root.page === 0 && Theme.character ? Theme.character : Theme.background
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }
    Sidebar {
        id: sidebar
        app: root
        anchors.top: parent.top
        anchors.bottom: parent.bottom
    }
    ScrollView {
        id: mainScroll
        anchors.left: sidebar.right
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: statusBar.top
        clip: true
        contentWidth: availableWidth
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
        ColumnLayout {
            id: mainBody
            x: 36
            y: 28
            width: Math.min(mainScroll.availableWidth - 72, 1180)
            spacing: 22
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    objectName: "breadcrumb"
                    text: "LAUNCHER  /  " + (root.page === 0 ? "PLAY" : root.pageNames[root.page].toUpperCase())
                    color: Theme.muted
                    font.family: Theme.fontFamily
                    font.pixelSize: 11
                    font.letterSpacing: 1.6
                    Layout.fillWidth: true
                }
                XButton {
                    iconOnly: true
                    iconName: "settings"
                    text: "Settings"
                    onClicked: root.nav(5)
                }
                Text {
                    text: root.selectedAccount() ? root.selectedAccount().displayName : "Not connected"
                    color: Theme.fg
                    font.family: Theme.fontFamily
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    Layout.leftMargin: 4
                }
                XButton {
                    id: accountChip
                    objectName: "accountChip"
                    iconOnly: true
                    iconName: "users"
                    text: "Accounts"
                    onClicked: root.nav(3)
                }
            }
            ColumnLayout {
                visible: root.page !== 0
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 6
                XLabel {
                    text: root.pageNames[root.page]
                    color: Theme.fg
                    font.pixelSize: Theme.textPage
                    font.weight: Font.Bold
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    maximumLineCount: 1
                }
                XLabel {
                    visible: text.length > 0
                    text: root.pageSubs[root.page]
                    Layout.fillWidth: true
                }
            }
            HomePage {
                app: root
                visible: root.page === 0
                Layout.fillWidth: true
            }
            DiscoverPage {
                app: root
                visible: root.page === 1
                Layout.fillWidth: true
            }
            LibraryPage {
                app: root
                visible: root.page === 2
                Layout.fillWidth: true
            }
            AccountsPage {
                app: root
                visible: root.page === 3
                Layout.fillWidth: true
            }
            MarketplacePage {
                app: root
                visible: root.page === 4
                Layout.fillWidth: true
            }
            SettingsPage {
                app: root
                visible: root.page === 5
                Layout.fillWidth: true
            }
            DiagnosticsPage {
                app: root
                visible: root.page === 6
                Layout.fillWidth: true
            }
            Item {
                Layout.preferredHeight: 24
            }
        }
    }
    Rectangle {
        id: statusBar
        anchors.left: sidebar.right
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 56
        color: root.state.error ? Qt.alpha(Theme.danger, Theme.dark ? 0.12 : 0.08) : Theme.bg
        Rectangle {
            height: 1
            width: parent.width
            color: Theme.line
        }
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 20
            anchors.rightMargin: 12
            spacing: 10
            XIcon {
                name: root.state.error ? "circle-alert" : "check"
                size: 15
            }
            XLabel {
                objectName: "statusMessage"
                text: root.state.message || "Ready."
                color: root.state.error ? Theme.danger : Theme.muted
                Layout.fillWidth: true
                font.pixelSize: Theme.textSmall
                maximumLineCount: 1
                elide: Text.ElideRight
                wrapMode: Text.NoWrap
            }
            BusyIndicator {
                running: (root.state.busy || []).length > 0
                visible: running
                implicitWidth: 20
                implicitHeight: 20
            }
            XButton {
                objectName: "statusCopy"
                text: "Copy message"
                iconOnly: true
                compact: true
                iconName: "copy"
                onClicked: Backend.copy(root.state.message || "")
            }
        }
    }
    LauncherDialogs {
        id: dialogs
        anchors.fill: parent
        app: root
    }
}
