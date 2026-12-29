package {
    import flash.display.InteractiveObject;
    import flash.display.Sprite;
    import flash.net.URLRequest;
    import flash.text.TextField;
    import flash.ui.*;

    // Tests properties of ContextMenu and classes related to it.
    public class Test extends Sprite {
        private static const BUILT_IN_ITEMS:Array = [
            "forwardAndBack", "loop", "play", "print", "quality", "rewind", "save", "zoom"
        ];
        private static const CLIPBOARD_ITEMS:Array = ["clear", "copy", "cut", "paste", "selectAll"];

        public function Test() {
            trace("isSupported: " + ContextMenu.isSupported);

            trace("// new menu");
            var menu:ContextMenu = new ContextMenu();
            traceMenu(menu);
            trace("same customItems: " + (menu.customItems === menu.customItems));
            trace("same builtInItems: " + (menu.builtInItems === menu.builtInItems));
            trace("same clipboardItems: " + (menu.clipboardItems === menu.clipboardItems));

            trace("// hideBuiltInItems");
            var builtInItems:ContextMenuBuiltInItems = menu.builtInItems;
            menu.hideBuiltInItems();
            traceMenu(menu);
            trace("same builtInItems: " + (menu.builtInItems === builtInItems));

            trace("// setters");
            menu.builtInItems = new ContextMenuBuiltInItems();
            menu.builtInItems.zoom = false;
            menu.clipboardItems.copy = true;
            menu.clipboardMenu = true;
            menu.customItems.push(new ContextMenuItem("first"));
            menu.customItems.push(new ContextMenuItem("second", true, false, false));
            traceMenu(menu);

            trace("// clone");
            set("clone", function():void {
                var copy:ContextMenu = ContextMenu(menu.clone());
                traceMenu(copy);
                trace("same customItems: " + (copy.customItems === menu.customItems));
                trace("same first item: " + (copy.customItems[0] === menu.customItems[0]));
                trace("same builtInItems: " + (copy.builtInItems === menu.builtInItems));
                trace("same clipboardItems: " + (copy.clipboardItems === menu.clipboardItems));
            });

            trace("// null values");
            set("customItems", function():void { menu.customItems = null; });
            set("builtInItems", function():void { menu.builtInItems = null; });
            set("clipboardItems", function():void { menu.clipboardItems = null; });
            traceMenu(menu);
            set("hideBuiltInItems", function():void { menu.hideBuiltInItems(); });
            traceMenu(menu);
            set("clone", function():void { traceMenu(ContextMenu(menu.clone())); });

            trace("// unusual custom items");
            menu = new ContextMenu();
            var items:Array = [null, "string", 1, new ContextMenuItem("item"), new Sprite()];
            set("customItems", function():void { menu.customItems = items; });
            trace("same customItems: " + (menu.customItems === items));
            trace("length: " + (menu.customItems ? menu.customItems.length : null));
            set("clone", function():void { trace(ContextMenu(menu.clone()).customItems); });

            trace("// ContextMenuItem");
            traceItem(new ContextMenuItem("caption"));
            traceItem(new ContextMenuItem(null));
            traceItem(new ContextMenuItem(""));
            traceItem(new ContextMenuItem("a\nb\tc\u0000d", true, false, false));
            var long:String = "0123456789";
            for (var i:int = 0; i < 4; i++) {
                long += long;
            }
            traceItem(new ContextMenuItem(long));
            for each (var caption:String in ["Copy", "Settings...", "Adobe", "Play", " space "]) {
                traceItem(new ContextMenuItem(caption));
            }
            var item:ContextMenuItem = new ContextMenuItem("item", true, false, false);
            var itemCopy:ContextMenuItem = item.clone();
            traceItem(itemCopy);
            trace("same item: " + (item === itemCopy));
            item.caption = null;
            item.separatorBefore = false;
            item.enabled = true;
            item.visible = true;
            traceItem(item);
            traceItem(itemCopy);

            trace("// ContextMenuBuiltInItems and ContextMenuClipboardItems");
            var builtIn:ContextMenuBuiltInItems = new ContextMenuBuiltInItems();
            trace(properties(builtIn, BUILT_IN_ITEMS));
            for each (var name:String in BUILT_IN_ITEMS) {
                builtIn[name] = false;
                trace(name + ": " + properties(builtIn, BUILT_IN_ITEMS));
            }
            set("clone", function():void { trace(properties(builtIn.clone(), BUILT_IN_ITEMS)); });
            var clipboard:ContextMenuClipboardItems = new ContextMenuClipboardItems();
            trace(properties(clipboard, CLIPBOARD_ITEMS));
            for each (name in CLIPBOARD_ITEMS) {
                clipboard[name] = !clipboard[name];
                trace(name + ": " + properties(clipboard, CLIPBOARD_ITEMS));
            }
            set("clone", function():void { trace(properties(clipboard.clone(), CLIPBOARD_ITEMS)); });

            trace("// ContextMenu.link");
            menu = new ContextMenu();
            var request:URLRequest = new URLRequest("http://example.org/");
            set("get", function():void { trace(menu.link); });
            set("set", function():void { menu.link = request; });
            set("compare", function():void { trace(menu.link === request); });
            set("clone", function():void { trace(ContextMenu(menu.clone()).link === request); });
            set("set null", function():void { menu.link = null; });
            set("get again", function():void { trace(menu.link); });

            trace("// InteractiveObject.contextMenu");
            for each (var object:InteractiveObject in [this, new Sprite(), new TextField(), stage]) {
                testObject(object);
            }
        }

        private function testObject(object:InteractiveObject):void {
            trace(object + ": " + object.contextMenu);
            var menu:ContextMenu = new ContextMenu();
            set("set", function():void { object.contextMenu = menu; });
            trace("same menu: " + (object.contextMenu === menu));
            set("set null", function():void { object.contextMenu = null; });
            trace(object.contextMenu);
        }

        private function traceMenu(menu:ContextMenu):void {
            if (menu == null) {
                trace(menu);
                return;
            }
            trace("customItems: " + (menu.customItems ? menu.customItems.length : null));
            for each (var item:ContextMenuItem in menu.customItems) {
                traceItem(item);
            }
            trace("builtInItems: " + properties(menu.builtInItems, BUILT_IN_ITEMS));
            trace("clipboardItems: " + properties(menu.clipboardItems, CLIPBOARD_ITEMS));
            trace("clipboardMenu: " + menu.clipboardMenu);
        }

        private function traceItem(item:ContextMenuItem):void {
            trace(
                "item: " + escape(item.caption) + ", " + item.separatorBefore + ", " + item.enabled + ", " + item.visible
            );
        }

        private function properties(object:Object, names:Array):String {
            if (object == null) {
                return "null";
            }
            var result:Array = [];
            for each (var name:String in names) {
                result.push(name + "=" + object[name]);
            }
            return result.join(" ");
        }

        private function set(name:String, callback:Function):void {
            try {
                callback();
                trace(name + ": no error");
            } catch (e:Error) {
                trace(name + ": " + Object(e).constructor + "\n  " + e.getStackTrace());
            }
        }
    }
}
