var savedChild = this.savedChild;
var hasSavedGrandchild = false;
for (var propertyName in savedChild) {
    if (propertyName == "savedGrandchild") {
        hasSavedGrandchild = true;
    }
}

trace("clipEvent onUnload self marker="
    + this.savedTarget.marker);
trace("clipEvent onUnload child exists="
    + (savedChild != undefined));
trace("clipEvent onUnload child has savedGrandchild="
    + hasSavedGrandchild);
