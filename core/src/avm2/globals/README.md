# AVM2 globals

This directory contains implementations of global definitions
(e.g. `Object`, `flash.geom.Point`, `flash.utils.getDefinitionByName`).

WARNING: Do *not* implement classes by copying their (decompiled) ActionScript
from the Adobe Flash `playerglobal.swf`.
This would violate copyright by making Ruffle re-distribute Adobe's code (and
will not even work in general, since Adobe's `playerglobal.swf` uses native
methods that Ruffle doesn't implement).

Globals are implemented as ActionScript code like `flash/geom/Point.as`.
The files included from `globals.as` are compiled into a `playerglobal_avm2.swf`
file at build time, which is included in the final Ruffle binary and loaded
during player initialization.

Flash's `playerglobal.swc` (specifically, its `library.swf`)
cannot be used as a drop-in replacement for our `playerglobal_avm2.swf`.
In addition to potential copyright issues around redistributing Flash's `playerglobal.swc`,
many of its classes rely on specific 'native' methods being provided
by the Flash VM, which Ruffle does not implement.

## Calling AS3 methods

Under some circumstances, it may be necessarily to call a method with an explicitly-qualified AS3 namespace:

```
var xml = <accessor />;
xml.AS3::appendChild(elem);
```

In order for this to generate efficient bytecode, you must have `namespace AS3 = "http://adobe.com/AS3/2006/builtin";` inside
your package declaration (see `GroupElement.as` for an example).
If you forget to do this, you'll get an error at compile-time:

Found getlex of "AS3" in method body.
Make sure you have `namespace AS3 = "http://adobe.com/AS3/2006/builtin";` in your `package` block

## Native methods

We support defining native methods (instance methods, class methods, and freestanding functions)
in ActionScript classes in playerglobal.
During the build process, we automatically generate a reference to a Rust function at the
corresponding path in Ruffle.

For example, the native method function `flash.system.Security.allowDomain`
expects a Rust function to be defined at `crate::avm2::globals::flash::system::security::allow_domain`.

This function is cast to a `NativeMethodImpl` function pointer.

If you're unsure of the path to use, just build Ruffle after marking the
`ActionScript` method as `native` - the compiler will produce an error
explaining where the Rust function needs to be defined.

The ActionScript method and the Rust function are automatically linked
together, and the Rust function will be invoked when the corresponding
function is called from ActionScript.

## Custom instance allocator

You can use a custom instance allocator method by applying the metadata
`[Ruffle(InstanceAllocator)]`
to your class definition.
A reference to a function named `<classname>_allocator` will be generated - this
should be an `AllocatorFn`.
This allocator will automatically be registered when the corresponding class is
loaded.

See `flash/events/Event.as` for an example

## Accessing fields and calling methods from native code

You can access fields of ActionScript objects from Rust code by annotating the
field in the class definition with `[Ruffle(NativeAccessible)]`, which will
record the slot id of the field.
After doing so, `Object::get_slot` can be used to access the slot.
See `flash/display/Loader.as` and `flash/display/loader.rs` for an example.

Similarly, you can also call methods of ActionScript objects from Rust code by
annotating methods with `[Ruffle(NativeCallable)]` and using `Value::call_method`.
See `flash/utils/Proxy.as` and `proxy_object.rs` for example usage.

## `[Ruffle(FastCall)]` annotation

As an optimization, native methods defined in playerglobals can be annotated with
`[Ruffle(FastCall)]` to make calling them faster under certain conditions.
However, the following conditions must all be met before declaring a method
`FastCall`:

- the method is declared as `static`, or the class the method is declared in is `final`;
- the method does not use default values for any of its arguments;
- the method does not use `...rest` arguments;
- the Rust function that defines the method does not throw exceptions (does not ever return `Err`);
- and the method's Rust function does not access any fields on the provided `activation` except for the `activation.context` field.

Only if all of these conditions are met can the method safely be annotated with
`[Ruffle(FastCall)]`.
In general, methods should not be marked `FastCall` unless there is a clear
performance improvement when doing so.

## API Versioning

Ruffle supports Flash's API versioning, which hides newer playerglobal definitions
(including methods/properties) from SWFs compiled with older API versions.
For example, see `Event.WORKER_STATE`

To add versioning to an API:

1. Determine the first version where it was added.
   This can be seen in the Flash Documentation (e.g. "Runtime Versions: Flash Player 11.4, AIR 3.4" for `Event.WORKER_STATE`)

2. Convert the Flash Player version to an API version number using the numbers on the far right of [this chart](https://github.com/ruffle-rs/ruffle/wiki/SWF-version-chart).
   For `Event.WORKER_STATE`, Flash Player 11.4 maps to API version "682".

3. Add an `[API("VersionCode")]` metadata to the definition.
   In the `Event.WORKER_STATE` example, this looks like:

   ```actionscript
   [API("682")]
   public static const WORKER_STATE:String = "workerState";
   ```

## `[Ruffle(PlayerVersion)]` annotation

Some definitions were added in a newer Flash Player without API versioning,
so SWFs of any version see them in that player, but they don't exist in older
players. Annotate them with the Flash Player version that added them (as in
[this chart](https://github.com/ruffle-rs/ruffle/wiki/SWF-version-chart)),
and they're removed when emulating an older player. For example,
`BlendMode.SHADER` exists only from Flash Player 10.0:

```actionscript
[Ruffle(PlayerVersion = "10.0")]
public static const SHADER:String = "shader";
```

The version is `major.minor.build.internal_build`, as in `Capabilities.version`
(e.g. `10.3.183.90`). Fewer parts stand for the first version starting with
them, e.g. `10.0.32` for the first 10.0.32 release.

Up to Flash Player 11, include the minor version, e.g. `10.0` instead of `10`,
to show which release added the definition. Later versions don't have minor
releases, so `32` is enough.

Ruffle emulates only a major version, which stands for the last release with
that major version, so emulating Flash Player 10 includes everything added up
to 10.3.

## Compiling

Java must be installed for the build process to complete.

ActionScript classes are processed by the `core/build_playerglobal`

The tool first uses 'asc.jar'
from the Flex SDK to compile these ActionScript files into
ABC (bytecode).
This tool is entirely self-contained, so we can include in our
repository without requiring the entire Flex SDK to be
installed.

The produced ABC files are then combined into the final
`playerglobal_avm2.swf` (which is written out into the build directory,
and not checked in to Git).

The `core/build_playerglobal` tool is automatically run by `core`'s build script
when any of our ActionScript classes are changed.

## Acknowledgments

Some ActionScript files were originally generated with
https://github.com/golfinq/ActionScript_Event_Builder based on the official AS3
reference.
