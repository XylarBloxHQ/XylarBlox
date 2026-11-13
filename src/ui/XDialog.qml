import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Modal with the app's own header and buttons. Put body content inside.
Dialog {
    id: dialog
    property string heading: ""
    property string confirmText: "Continue"
    property string cancelText: "Cancel"
    property string confirmIcon: "check"
    property bool danger: false
    property bool showCancel: true
    property bool showConfirm: true
    default property alias body: bodyColumn.data
    signal confirmed
    modal: true
    width: Math.min(560, parent ? parent.width - 64 : 560)
    anchors.centerIn: parent
    padding: 24
    topPadding: 22
    closePolicy: Popup.CloseOnEscape
    Overlay.modal: Rectangle {
        color: Qt.alpha("#000000", Theme.dark ? 0.55 : 0.35)
    }
    background: Rectangle {
        color: Theme.panel
        radius: Theme.radius + 2
        border.color: Theme.line
    }
    header: Item {
        implicitHeight: title.implicitHeight + 24
        XLabel {
            id: title
            x: 24
            y: 22
            width: parent.width - 48
            text: dialog.heading
            color: Theme.fg
            font.pixelSize: 18
            font.weight: Font.Bold
        }
    }
    contentItem: ColumnLayout {
        id: bodyColumn
        spacing: 12
    }
    footer: Item {
        implicitHeight: buttons.implicitHeight + 24
        RowLayout {
            id: buttons
            anchors.right: parent.right
            anchors.rightMargin: 24
            anchors.top: parent.top
            spacing: 8
            XButton {
                visible: dialog.showCancel
                text: dialog.cancelText
                quiet: true
                onClicked: dialog.reject()
            }
            XButton {
                visible: dialog.showConfirm
                objectName: "dialogConfirm"
                text: dialog.confirmText
                iconName: dialog.confirmIcon
                primary: !dialog.danger
                danger: dialog.danger
                onClicked: {
                    dialog.confirmed();
                    dialog.accept();
                }
            }
        }
    }
}
