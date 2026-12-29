// Tests using the super object as a regular object: reading, writing,
// deleting and enumerating its properties, passing it to operators and
// calling methods of Object on it.
//
// The object used in the tests has 3 levels, and every level (and the object
// itself) has its own property and shares a property with the other levels.
function Base() {}
Base.prototype.name = "Base";
Base.prototype.onBase = "on Base";
Base.prototype.toString = function() { return "[" + this.name + "]"; };

function Middle() {}
Middle.prototype = new Base();
Middle.prototype.name = "Middle";
Middle.prototype.onMiddle = "on Middle";
Middle.prototype.addProperty("virtual", function() {
    trace("getter called on " + this.id);
    return "virtual";
}, function(value) {
    trace("setter called on " + this.id + " with " + value);
});

function Top() {
    this.id = "instance";
    this.name = "instance";
}
Top.prototype = new Middle();
Top.prototype.name = "Top";
Top.prototype.onTop = "on Top";
Top.prototype.run = function(callback) {
    callback(super, this);
};

var names = ["id", "name", "onTop", "onMiddle", "onBase", "missing", "virtual", "__proto__", "constructor", "__constructor__"];

function test(title, callback) {
    trace("// " + title);
    new Top().run(callback);
}

function keys(target) {
    var result = [];
    for (var key in target) {
        result.push(key);
    }
    return result.join(", ");
}

function describe(target, zuper, self) {
    if (target === self) {
        return "this";
    } else if (target === Top.prototype) {
        return "Top.prototype";
    } else if (target === Middle.prototype) {
        return "Middle.prototype";
    } else if (target === Base.prototype) {
        return "Base.prototype";
    } else if (target === Object.prototype) {
        return "Object.prototype";
    } else if (target === Top) {
        return "Top";
    } else if (target === Middle) {
        return "Middle";
    } else if (target === Base) {
        return "Base";
    } else if (target === Object) {
        return "Object";
    }
    return typeof target + " " + target;
}

test("reading", function(zuper, self) {
    for (var i = 0; i < names.length; i++) {
        trace(names[i] + ": " + describe(zuper[names[i]], zuper, self) + ", own: " + zuper.hasOwnProperty(names[i]) + ", enumerable: " + zuper.isPropertyEnumerable(names[i]));
    }
});

test("types and operators", function(zuper, self) {
    trace("typeof: " + typeof zuper);
    trace("string: " + zuper);
    trace("number: " + Number(zuper));
    trace("boolean: " + Boolean(zuper));
    trace("== this: " + (zuper == self));
    trace("=== this: " + (zuper === self));
    trace("== itself: " + (zuper == zuper));
    trace("=== itself: " + (zuper === zuper));
    trace("== Top.prototype: " + (zuper == Top.prototype));
    trace("instanceof Top: " + (zuper instanceof Top));
    trace("instanceof Middle: " + (zuper instanceof Middle));
    trace("instanceof Base: " + (zuper instanceof Base));
    trace("instanceof Object: " + (zuper instanceof Object));
    trace("Top.prototype.isPrototypeOf: " + Top.prototype.isPrototypeOf(zuper));
    trace("Middle.prototype.isPrototypeOf: " + Middle.prototype.isPrototypeOf(zuper));
    trace("super.isPrototypeOf: " + zuper.isPrototypeOf(self));
});

test("enumeration", function(zuper, self) {
    trace("super: " + keys(zuper));
    trace("this: " + keys(self));
});

test("writing", function(zuper, self) {
    for (var i = 0; i < names.length - 3; i++) {
        zuper[names[i]] = "written";
        trace(names[i] + ": super " + zuper[names[i]] + ", this " + self[names[i]] + ", Top.prototype " + Top.prototype[names[i]] + ", Middle.prototype " + Middle.prototype[names[i]]);
    }
    trace("super: " + keys(zuper));
    trace("this: " + keys(self));
});

test("deleting", function(zuper, self) {
    for (var i = 0; i < names.length - 3; i++) {
        trace(names[i] + ": " + delete zuper[names[i]] + ", super " + zuper[names[i]] + ", this " + self[names[i]]);
    }
});

test("addProperty", function(zuper, self) {
    trace(zuper.addProperty("added", function() { return "getter"; }, null));
    trace("super " + zuper.added + ", this " + self.added + ", Top.prototype " + Top.prototype.added);
});

test("watch", function(zuper, self) {
    trace(zuper.watch("id", function(name, oldValue, newValue) {
        trace("watcher called: " + name + ", " + oldValue + ", " + newValue);
        return newValue;
    }));
    zuper.id = "through super";
    self.id = "through this";
    trace("super " + zuper.id + ", this " + self.id);
    trace(zuper.unwatch("id"));
    trace(self.unwatch("id"));
});

test("ASSetPropFlags", function(zuper, self) {
    ASSetPropFlags(zuper, "id", 1);
    trace("this: " + keys(self));
    ASSetPropFlags(zuper, null, 1);
    trace("this: " + keys(self));
    trace("super: " + keys(zuper));
    ASSetPropFlags(self, null, 0, 1);
});

test("valueOf and toString", function(zuper, self) {
    trace("valueOf: " + describe(zuper.valueOf(), zuper, self));
    trace("toString: " + zuper.toString());
    trace("toLocaleString: " + zuper.toLocaleString());
});

test("changing __proto__", function(zuper, self) {
    zuper.__proto__ = {name: "other", onOther: "on other"};
    trace("super.name: " + zuper.name + ", this.name: " + self.name);
    trace("super.onOther: " + zuper.onOther + ", this.onOther: " + self.onOther);
    trace("this.__proto__: " + describe(self.__proto__, zuper, self));
    trace("super.__proto__: " + describe(zuper.__proto__, zuper, self));
});

test("changing __proto__ of this", function(zuper, self) {
    self.__proto__ = {name: "other", onOther: "on other", __proto__: {name: "other parent"}};
    trace("super.name: " + zuper.name + ", this.name: " + self.name);
    trace("super.__proto__: " + describe(zuper.__proto__, zuper, self));
});

test("array methods", function(zuper, self) {
    trace("length: " + zuper.length);
    trace(Array.prototype.push.call(zuper, "a", "b"));
    trace("super " + zuper[0] + " " + zuper.length + ", this " + self[0] + " " + self.length);
});

trace("// super of other objects");
var getSuper = function() { return super; };
var kinds = ["object", "array", "date", "_root", "string", "function"];
var targets = [{}, [1, 2, 3], new Date(0), _root, new String("text"), function() {}];
var parents = [Object, Array, Date, MovieClip, String, Function];
for (var i = 0; i < targets.length; i++) {
    parents[i].prototype.marker = kinds[i] + " prototype";
    targets[i].marker = kinds[i];
    targets[i].getSuper = getSuper;
    var zuper = targets[i].getSuper();
    trace(kinds[i] + ": " + typeof zuper + ", __proto__: " + typeof zuper.__proto__ + ", length: " + typeof zuper.length + " " + zuper.length
        + ", getSuper: " + typeof zuper.getSuper + ", marker: " + typeof zuper.marker + " " + zuper.marker + ", this.marker: " + targets[i].marker);
}
