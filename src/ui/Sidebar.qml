import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

Rectangle {
    id: sidebar
    required property var app
    objectName: "sidebar"
    readonly property bool labels: app.cfg.navLabels === true
    width: labels ? 216 : 76
    Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
    color: Theme.sidebar
    Rectangle {
        anchors.right: parent.right
        width: 1
        height: parent.height
        color: Theme.line
    }
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: sidebar.labels ? 12 : 16
        anchors.topMargin: 24
        spacing: 10
        RowLayout {
            Layout.leftMargin: sidebar.labels ? 8 : 6
            Layout.bottomMargin: 18
            spacing: 10
            Image {
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                source: Theme.dark ? "qrc:/assets/XylarBloxWHITE.png" : "qrc:/assets/XylarBloxDARK.png"
                fillMode: Image.PreserveAspectFit
                sourceSize.width: 96
                smooth: true
            }
            Text {
                visible: sidebar.labels
                text: "XylarBlox"
                color: Theme.fg
                font.family: Theme.fontFamily
                font.pixelSize: 17
                font.weight: Font.Bold
            }
        }
        Repeater {
            model: [
                {n: "Home", i: "house", p: 0},
                {n: "Discover", i: "compass", p: 1},
                {n: "Library", i: "library-big", p: 2},
                {n: "Accounts", i: "users", p: 3},
                {n: "Marketplace", i: "package", p: 4}
            ]
            delegate: NavItem {
                required property var modelData
                objectName: "nav-" + modelData.n.toLowerCase()
                Layout.fillWidth: true
                text: modelData.n
                iconName: modelData.i
                showLabel: sidebar.labels
                selected: sidebar.app.page === modelData.p
                onClicked: sidebar.app.nav(modelData.p)
            }
        }
        Item { Layout.fillHeight: true }
        NavItem {
            Layout.fillWidth: true
            text: "Settings"
            iconName: "settings"
            showLabel: sidebar.labels
            selected: sidebar.app.page === 5
            attention: sidebar.app.state.updateAvailable === true || (sidebar.app.state.runtime || {}).cordialLeftover > 0
            onClicked: sidebar.app.nav(5)
        }
        NavItem {
            Layout.fillWidth: true
            text: "Diagnostics"
            iconName: "activity"
            showLabel: sidebar.labels
            selected: sidebar.app.page === 6
            onClicked: sidebar.app.nav(6)
        }
        Text {
            visible: sidebar.labels
            Layout.leftMargin: 12
            Layout.topMargin: 10
            text: "Version " + (sidebar.app.state.version || "")
            color: Theme.muted
            font.family: Theme.fontFamily
            font.pixelSize: 11
        }
    }
}
