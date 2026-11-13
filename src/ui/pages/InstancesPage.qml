import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var sessions: app.state.instances || []
    spacing: 18
    function duration(s) {
        var m = Math.floor(s / 60);
        return m >= 60 ? Math.floor(m / 60) + " h " + (m % 60) + " min" : m > 0 ? m + " min" : s + " s";
    }
    XLabel {
        Layout.fillWidth: true
        text: app.linux ? "Roblox sessions started from XylarBlox. They close when XylarBlox quits."
                        : "Roblox windows started from XylarBlox."
    }
    Repeater {
        model: view.sessions
        delegate: XCard {
            required property var modelData
            Layout.fillWidth: true
            padding: 18
            RowLayout {
                Layout.fillWidth: true
                spacing: 14
                Rectangle {
                    width: 10
                    height: 10
                    radius: 5
                    color: modelData.active ? Theme.success : Qt.alpha(Theme.fg, 0.3)
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    XLabel {
                        text: modelData.place || "Roblox"
                        color: Theme.fg
                        font.weight: Font.DemiBold
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        maximumLineCount: 1
                    }
                    XLabel {
                        text: modelData.status + " · " + view.duration(modelData.elapsed) + " · profile " + modelData.profile
                        font.pixelSize: Theme.textSmall
                        Layout.fillWidth: true
                    }
                }
                XButton {
                    text: "Stop"
                    iconName: "x"
                    compact: true
                    danger: true
                    visible: modelData.active
                    onClicked: app.confirmStop(modelData.pid)
                }
            }
            RowLayout {
                visible: !!modelData.error
                Layout.fillWidth: true
                XLabel {
                    text: modelData.error || ""
                    color: Theme.danger
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    wrapMode: Text.WrapAnywhere
                    maximumLineCount: 4
                    elide: Text.ElideRight
                }
                XButton {
                    text: "Copy error"
                    iconOnly: true
                    compact: true
                    quiet: true
                    iconName: "copy"
                    onClicked: Backend.copy(modelData.error)
                }
            }
        }
    }
    EmptyState {
        visible: view.sessions.length === 0
        iconName: "panels-top-left"
        heading: "Roblox isn't running"
        description: app.state.os === "macos" ? "macOS hands Roblox over to the system, so its window isn't listed here." : "Start Roblox from Home and it shows up here."
        actions: [
            XButton {
                text: "Open Roblox"
                iconName: "play"
                primary: true
                enabled: app.canPlay
                onClicked: app.send("openRuntime")
            }
        ]
    }
}
