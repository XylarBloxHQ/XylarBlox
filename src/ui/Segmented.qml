import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Compact tab strip for switching views inside a page.
Rectangle {
    id: seg
    property var options: []
    property int currentIndex: 0
    signal activated(int index)
    implicitHeight: 38
    implicitWidth: strip.implicitWidth + 8
    radius: Theme.radiusSmall + 2
    color: Qt.alpha(Theme.subtle, 0.6)
    RowLayout {
        id: strip
        anchors.fill: parent
        anchors.margins: 4
        spacing: 2
        Repeater {
            model: seg.options
            delegate: AbstractButton {
                id: tab
                required property var modelData
                required property int index
                objectName: "tab-" + index
                Layout.fillHeight: true
                implicitWidth: tabRow.implicitWidth + 26
                hoverEnabled: true
                focusPolicy: Qt.StrongFocus
                text: typeof modelData === "string" ? modelData : modelData.n
                Accessible.role: Accessible.PageTab
                onClicked: {
                    seg.currentIndex = index;
                    seg.activated(index);
                }
                background: Rectangle {
                    radius: Theme.radiusSmall
                    color: seg.currentIndex === tab.index ? Theme.panel : tab.hovered ? Qt.alpha(Theme.panel, 0.4) : "transparent"
                    border.width: tab.visualFocus ? 2 : 0
                    border.color: Theme.accent
                }
                contentItem: Item {
                    Row {
                        id: tabRow
                        anchors.centerIn: parent
                        spacing: 7
                        XIcon {
                            visible: typeof tab.modelData !== "string" && !!tab.modelData.i
                            name: visible ? tab.modelData.i : "package"
                            size: 15
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            objectName: "buttonLabel"
                            text: tab.text
                            color: seg.currentIndex === tab.index ? Theme.fg : Qt.alpha(Theme.fg, 0.7)
                            font.family: Theme.fontFamily
                            font.pixelSize: 13
                            font.weight: seg.currentIndex === tab.index ? Font.DemiBold : Font.Normal
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }
            }
        }
    }
}
