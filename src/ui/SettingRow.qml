import QtQuick
import QtQuick.Layouts
import "."

// A labelled setting with its control on the right.
RowLayout {
    id: row
    property string title: ""
    property string description: ""
    default property alias control: slot.data
    Layout.fillWidth: true
    spacing: 16
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 3
        XLabel {
            text: row.title
            color: Theme.fg
            font.pixelSize: Theme.textBody
            Layout.fillWidth: true
        }
        XLabel {
            visible: text.length > 0
            text: row.description
            font.pixelSize: Theme.textSmall
            Layout.fillWidth: true
        }
    }
    RowLayout {
        id: slot
        spacing: 8
    }
}
