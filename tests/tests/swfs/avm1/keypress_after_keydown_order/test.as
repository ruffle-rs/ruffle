function attach(parent, symbol, name) {
    return parent.attachMovie(symbol, name, parent.getNextHighestDepth());
}

function setUpChain(testClip, onSecondFrame2) {
    var first = attach(testClip, "Holder", "first");
    var second = attach(testClip, "Holder", "second");
    first.onFrame2 = function() {
        second.gotoAndStop(2);
    };
    second.onFrame2 = onSecondFrame2;
}

function clipEventAttachesCase(name, attachingEvent) {
    return {
        name: name,
        setUp: function(testClip) {
            var holder = attach(testClip, "EventHolder", "holder");
            holder.onChildEvent = function(event) {
                trace("onClipEvent(" + event + ") of " + this.child);

                if (event == attachingEvent) {
                    attach(testClip, "Receiver", "receiver");
                }
            };
        },
        onKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    };
}

function ClassClip() {
    trace("ClassClip constructor begin " + this);
    attach(this, "Receiver", "receiver");
    trace("ClassClip constructor end " + this);
}
ClassClip.prototype = new MovieClip();
Object.registerClass("ClassClip", ClassClip);

var cases = [
    {
        name: "attachInListener",
        onKeyDown: function(testClip) {
            attach(testClip, "Receiver", "receiver");
        }
    },
    {
        name: "gotoPlacesInListener",
        setUp: function(testClip) {
            attach(testClip, "ReceiverHolder", "holder");
        },
        onKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    },
    {
        name: "removeInListener",
        setUp: function(testClip) {
            attach(testClip, "Receiver", "receiver");
        },
        onKeyDown: function(testClip) {
            testClip.receiver.removeMovieClip();
        }
    },
    {
        name: "hideInListener",
        setUp: function(testClip) {
            attach(testClip, "Receiver", "receiver");
        },
        onKeyDown: function(testClip) {
            testClip.receiver._visible = false;
        }
    },
    {
        name: "constructorInListener",
        onKeyDown: function(testClip) {
            attach(testClip, "ClassClip", "instance");
        }
    },
    {
        name: "frameScriptAttaches",
        setUp: function(testClip) {
            var holder = attach(testClip, "Holder", "holder");
            holder.onFrame2 = function() {
                attach(testClip, "Receiver", "receiver");
            };
        },
        onKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    },
    clipEventAttachesCase("initializeAttaches", "initialize"),
    clipEventAttachesCase("constructAttaches", "construct"),
    clipEventAttachesCase("loadAttaches", "load"),
    {
        name: "frameScriptRemoves",
        setUp: function(testClip) {
            attach(testClip, "Receiver", "receiver");
            var holder = attach(testClip, "Holder", "holder");
            holder.onFrame2 = function() {
                testClip.receiver.removeMovieClip();
            };
        },
        onKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    },
    {
        name: "frameScriptHides",
        setUp: function(testClip) {
            attach(testClip, "Receiver", "receiver");
            var holder = attach(testClip, "Holder", "holder");
            holder.onFrame2 = function() {
                testClip.receiver._visible = false;
            };
        },
        onKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    },
    {
        name: "clipKeyDownFrameScriptAttaches",
        setUp: function(testClip) {
            var holder = attach(testClip, "Holder", "holder");
            holder.onFrame2 = function() {
                attach(testClip, "Receiver", "receiver");
            };
        },
        onClipKeyDown: function(testClip) {
            testClip.holder.gotoAndStop(2);
        }
    },
    {
        name: "clipKeyDownChainAttaches",
        setUp: function(testClip) {
            setUpChain(testClip, function() {
                attach(testClip, "Receiver", "receiver");
            });
        },
        onClipKeyDown: function(testClip) {
            testClip.first.gotoAndStop(2);
        }
    },
    {
        name: "chainOrder",
        setUp: function(testClip) {
            attach(testClip, "Receiver", "receiver");
            setUpChain(testClip, function() {});
        },
        onKeyDown: function(testClip) {
            testClip.first.gotoAndStop(2);
        }
    }
];

// The same order as the key presses in input.json.
var keys = ["<Insert>", "\"a\""];

var runs = [];

for (var k = 0; k < keys.length; k++) {
    for (var c = 0; c < cases.length; c++) {
        runs.push({key: keys[k], testCase: cases[c]});
    }
}

var currentCase;
var testClip;

function startNextRun() {
    var run = runs.shift();

    if (run == undefined) {
        currentCase = undefined;
        Key.removeListener(listener);
        trace("Done");

        return;
    }

    trace("case " + run.testCase.name + ", key " + run.key);
    currentCase = run.testCase;
    testClip = _root.createEmptyMovieClip(currentCase.name, _root.getNextHighestDepth());

    if (currentCase.setUp != undefined) {
        currentCase.setUp(testClip);
    }
}

function onClipKeyDown() {
    if (currentCase == undefined) {
        return;
    }

    trace("onClipEvent(keyDown) begin " + Key.getCode());

    if (currentCase.onClipKeyDown != undefined) {
        currentCase.onClipKeyDown(testClip);
    }

    trace("onClipEvent(keyDown) end");
}

var listener = new Object();
listener.onKeyDown = function() {
    trace("Key listener onKeyDown begin " + Key.getCode());

    if (currentCase.onKeyDown != undefined) {
        currentCase.onKeyDown(testClip);
    }

    trace("Key listener onKeyDown end");
};
listener.onKeyUp = function() {
    trace("Key listener onKeyUp " + Key.getCode());
    trace("");
    testClip.removeMovieClip();
    startNextRun();
};
Key.addListener(listener);

startNextRun();
stop();
