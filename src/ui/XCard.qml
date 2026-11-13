import QtQuick
import QtQuick.Layouts
import "."

Rectangle {
    id: card
    default property alias content: inner.data
    property int padding: Theme.pad
    property alias spacing: inner.spacing
    color: Theme.background || Theme.glass ? Qt.alpha(Theme.panel, 0.9) : Theme.panel
    border.color: Theme.line
    border.width: 1
    radius: Theme.radius
    implicitHeight: inner.implicitHeight + padding * 2
    ColumnLayout {
        id: inner
        x: card.padding
        y: card.padding
        width: Math.max(0, card.width - card.padding * 2)
        spacing: 12
    }
}
