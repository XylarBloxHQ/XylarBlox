import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    property string query: ""
    readonly property int columns: Math.max(2, Math.floor((width + 16) / (184 + 16)))
    readonly property real tileWidth: (width - 16 * (columns - 1)) / columns
    readonly property var all: app.cfg.games || []
    readonly property var shown: filtered()
    spacing: 20

    function filtered() {
        var list = all;
        if (tabs.currentIndex === 1)
            list = list.filter(function (g) { return app.isFavorite(g.placeId); });
        else if (tabs.currentIndex === 2)
            list = (app.cfg.recent || []).map(function (id) {
                return all.find(function (g) { return g.placeId === id; });
            }).filter(function (g) { return g !== undefined; });
        var q = query.trim().toLowerCase();
        if (q.length > 0)
            list = list.filter(function (g) {
                return (g.name || "").toLowerCase().indexOf(q) >= 0 || (g.creator || "").toLowerCase().indexOf(q) >= 0;
            });
        return list;
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        Segmented {
            id: tabs
            objectName: "libraryTabs"
            options: [
                {n: "All", i: "library-big"},
                {n: "Favorites", i: "star"},
                {n: "Recently played", i: "play"}
            ]
        }
        Item { Layout.fillWidth: true }
        XField {
            Layout.preferredWidth: 260
            placeholderText: "Filter by name or creator"
            onTextChanged: view.query = text
        }
    }
    Flow {
        visible: view.shown.length > 0
        Layout.fillWidth: true
        spacing: 16
        Repeater {
            model: view.shown
            delegate: GameCard {
                required property var modelData
                app: view.app
                game: modelData
                width: view.tileWidth
            }
        }
    }
    EmptyState {
        visible: view.shown.length === 0
        iconName: tabs.currentIndex === 1 ? "star" : "library-big"
        heading: view.query.length > 0 ? "Nothing matches “" + view.query + "”"
                 : tabs.currentIndex === 1 ? "No favorites yet"
                 : tabs.currentIndex === 2 ? "Nothing played yet"
                 : "Your library is empty"
        description: view.query.length > 0 ? "Try another name, or clear the filter."
                     : tabs.currentIndex === 1 ? "Hover a game and press the star to keep it here."
                     : tabs.currentIndex === 2 ? "Games you start from XylarBlox show up here."
                     : "Look up a game by its link and it's saved here."
        actions: [
            XButton {
                visible: view.query.length === 0 && tabs.currentIndex === 0
                text: "Go to Discover"
                iconName: "compass"
                primary: true
                onClicked: app.nav(1)
            }
        ]
    }
}
