import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property string saved: JSON.stringify(app.cfg.flags || {}, null, 2)
    readonly property bool dirty: flagEditor.text !== saved
    onSavedChanged: if (!flagEditor.activeFocus) flagEditor.text = saved
    spacing: 18

    XCard {
        Layout.fillWidth: true
        RowLayout {
            Layout.fillWidth: true
            XLabel {
                Layout.fillWidth: true
                text: "Advanced. Only flags Roblox still allows are accepted; anything else is rejected with the reason."
            }
            XButton {
                text: "Roblox's flag policy"
                iconName: "external-link"
                quiet: true
                compact: true
                onClicked: app.destination("policy")
            }
        }
        TextArea {
            id: flagEditor
            objectName: "flagEditor"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(180, contentHeight + 32)
            text: view.saved
            font.family: Theme.monoFamily
            font.pixelSize: 13
            color: Theme.fg
            selectByMouse: true
            wrapMode: TextEdit.WrapAnywhere
            padding: 14
            background: Rectangle {
                radius: Theme.radiusSmall
                color: Theme.dark ? Qt.darker(Theme.panel, 1.25) : Theme.bg
                border.width: flagEditor.activeFocus ? 2 : 1
                border.color: flagEditor.activeFocus ? Theme.accent : Theme.line
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            XButton {
                objectName: "saveFlags"
                text: "Save"
                iconName: "check"
                primary: true
                enabled: view.dirty
                onClicked: app.send("saveFlags", {text: flagEditor.text})
            }
            XButton {
                text: "Discard changes"
                quiet: true
                visible: view.dirty
                onClicked: flagEditor.text = view.saved
            }
            Item { Layout.fillWidth: true }
            XButton {
                text: "Import"
                iconName: "folder-open"
                compact: true
                onClicked: app.pick("importFlags", false)
            }
            XButton {
                text: "Export"
                iconName: "download"
                compact: true
                onClicked: app.pick("exportFlags", true)
            }
        }
    }
    XCard {
        Layout.fillWidth: true
        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            XLabel {
                Layout.fillWidth: true
                text: view.dirty ? "Save your edits before applying them." : "Saved flags are written to Roblox when you apply them; the original file is backed up first."
            }
            XButton {
                text: "Restore original"
                iconName: "rotate-ccw"
                quiet: true
                enabled: !!app.state.target
                onClicked: app.confirmRollback()
            }
            XButton {
                text: "Apply"
                iconName: "check"
                primary: true
                enabled: !!app.state.target && !view.dirty
                onClicked: app.confirmApply()
            }
        }
    }
    XCard {
        Layout.fillWidth: true
        spacing: 6
        XLabel {
            text: "Accepted flags"
            color: Theme.fg
            font.weight: Font.DemiBold
        }
        Repeater {
            model: app.state.flagCatalog || []
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                XLabel {
                    text: modelData.name
                    color: Theme.fg
                    Layout.fillWidth: true
                    font.family: Theme.monoFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                }
                XLabel {
                    text: modelData.type + " · " + modelData.range
                    font.pixelSize: Theme.textSmall
                }
            }
        }
    }
}
