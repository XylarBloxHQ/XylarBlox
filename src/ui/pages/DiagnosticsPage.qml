import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var d: app.state.diagnostics || ({})
    readonly property var failure: d.macobloxLastFailure || null
    spacing: 18

    XCard {
        visible: !!view.failure
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            spacing: 10
            XIcon { name: "circle-alert"; size: 18 }
            XLabel {
                text: "Roblox last stopped with an error"
                color: Theme.fg
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }
        }
        XLabel {
            text: view.failure ? view.failure.message : ""
            Layout.fillWidth: true
            color: Theme.danger
        }
        XLabel {
            text: view.failure ? view.failure.engineLog || "" : ""
            visible: text.length > 0
            Layout.fillWidth: true
            font.family: Theme.monoFamily
            font.pixelSize: 11
            wrapMode: Text.WrapAnywhere
        }
        XButton {
            text: "Copy"
            iconName: "copy"
            compact: true
            onClicked: Backend.copy(view.failure.message + "\n" + (view.failure.engineLog || ""))
        }
    }
    XCard {
        Layout.fillWidth: true
        padding: 8
        spacing: 0
        Repeater {
            model: [
                {k: "System", v: (app.state.os || "") + " · " + (view.d.architecture || "") + " · " + (view.d.logicalCpus || "?") + " CPUs"},
                {k: "Display", v: view.d.display || "Unknown"},
                {k: "Launcher memory", v: view.d.resources && view.d.resources.rssKiB ? Math.round(view.d.resources.rssKiB / 1024) + " MB" : "Unavailable"},
                {k: "Roblox", v: app.clientReady ? (app.rt.clientVersion || "Installed") : "Not installed"},
                {k: "Data folder", v: view.d.dataDirectory || ""}
            ]
            delegate: Item {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                implicitHeight: 44
                Rectangle {
                    visible: index > 0
                    x: 12
                    width: parent.width - 24
                    height: 1
                    color: Theme.line
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 16
                    XLabel {
                        text: modelData.k
                        Layout.preferredWidth: 160
                    }
                    XLabel {
                        text: modelData.v
                        color: Theme.fg
                        Layout.fillWidth: true
                        elide: Text.ElideMiddle
                        wrapMode: Text.NoWrap
                    }
                }
            }
        }
    }
    XCard {
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                XLabel {
                    text: "Full report"
                    color: Theme.fg
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                XLabel {
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: "Includes local paths and system details, never passwords or cookies. Check it before sharing."
                }
            }
            XButton {
                text: reportText.visible ? "Hide" : "Show"
                quiet: true
                compact: true
                onClicked: reportText.visible = !reportText.visible
            }
            XButton {
                text: "Copy"
                iconName: "copy"
                compact: true
                onClicked: Backend.copy(JSON.stringify(view.d, null, 2))
            }
            XButton {
                text: "Export"
                iconName: "download"
                compact: true
                onClicked: app.pick("diagnostics", true)
            }
        }
        XLabel {
            id: reportText
            visible: false
            text: JSON.stringify(view.d, null, 2)
            Layout.fillWidth: true
            color: Theme.fg
            font.family: Theme.monoFamily
            font.pixelSize: 11
            wrapMode: Text.WrapAnywhere
        }
    }
    XCard {
        Layout.fillWidth: true
        padding: 20
        SettingRow {
            title: "Is Roblox down?"
            description: "Roblox's status page shows outages on their side."
            XButton {
                text: "Roblox status"
                iconName: "external-link"
                compact: true
                onClicked: app.destination("status")
            }
        }
    }
}
