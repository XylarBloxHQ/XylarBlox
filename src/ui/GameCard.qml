import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Saved experience: Roblox's icon, title and live player count. Clicking the
// tile opens details; Play uses the same launch path as the home screen.
Item {
    id: card
    required property var app
    required property var game
    readonly property bool favorite: app.isFavorite(game.placeId)
    implicitWidth: 184
    implicitHeight: column.implicitHeight
    ColumnLayout {
        id: column
        width: card.width
        spacing: 8
        Rectangle {
            id: tile
            Layout.fillWidth: true
            Layout.preferredHeight: width
            radius: Theme.radius
            color: Theme.subtle
            clip: true
            Image {
                id: art
                anchors.fill: parent
                source: card.game.image || ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                sourceSize.width: 384
                sourceSize.height: 384
            }
            Text {
                anchors.centerIn: parent
                visible: art.status !== Image.Ready
                text: (card.game.name || "?").substring(0, 1).toUpperCase()
                color: Qt.alpha(Theme.fg, 0.35)
                font.family: Theme.fontFamily
                font.pixelSize: 54
                font.bold: true
            }
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: "#000000"
                opacity: hover.hovered ? 0.35 : 0
                Behavior on opacity { enabled: Theme.motion; NumberAnimation { duration: 120 } }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: card.app.showGame(card.game.placeId)
            }
            HoverHandler {
                id: hover
            }
            XButton {
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.margins: 8
                visible: hover.hovered || card.favorite || activeFocus
                iconOnly: true
                compact: true
                iconName: "star"
                primary: card.favorite
                text: card.favorite ? "Remove from favorites" : "Add to favorites"
                onClicked: card.app.send("favorite", {id: card.game.placeId})
            }
            XButton {
                anchors.centerIn: parent
                visible: hover.hovered || activeFocus
                primary: true
                text: card.app.state.os === "linux" ? "Open Roblox" : "Play"
                iconName: "play"
                enabled: card.app.canPlay
                onClicked: card.app.play(card.game.placeId)
            }
        }
        XLabel {
            text: card.game.name || "Experience"
            color: Theme.fg
            font.pixelSize: 13
            font.weight: Font.DemiBold
            Layout.fillWidth: true
            maximumLineCount: 1
            elide: Text.ElideRight
            wrapMode: Text.NoWrap
        }
        XLabel {
            Layout.topMargin: -4
            // Player counts are a snapshot from when the game was saved, so
            // the tile shows the creator; live counts appear in details.
            text: card.game.creator ? "By " + card.game.creator : "Roblox experience"
            font.pixelSize: Theme.textSmall
            Layout.fillWidth: true
            maximumLineCount: 1
            elide: Text.ElideRight
            wrapMode: Text.NoWrap
        }
    }
}
