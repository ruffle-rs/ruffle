package {
	import flash.display.Sprite;

	public class Test extends Sprite {
	}
}

function normalImport() {
	import flash.utils.getQualifiedClassName;
	import com.very.long.namespace.example;
	import end_with_dollar.Base$;
	import flash.utils.ByteArray;

	trace(getQualifiedClassName(Test));

	trace(getQualifiedClassName(flash.utils.ByteArray));

	trace(getQualifiedClassName(example));

	trace(getQualifiedClassName(new example()));

	trace(getQualifiedClassName(int));

	trace(getQualifiedClassName(String));

	trace(getQualifiedClassName(new flash.utils.ByteArray()));

	trace(getQualifiedClassName(new String()));

	trace(getQualifiedClassName(null));
	trace(getQualifiedClassName(undefined));

	trace(getQualifiedClassName(Base$));
	trace(getQualifiedClassName(new Base$()));
}

function avmplusImport() {
	import avmplus.getQualifiedClassName;
	import com.very.long.namespace.example;
	import end_with_dollar.Base$;
	import flash.utils.ByteArray;

	trace(getQualifiedClassName(Test));

	trace(getQualifiedClassName(flash.utils.ByteArray));

	trace(getQualifiedClassName(example));

	trace(getQualifiedClassName(new example()));

	trace(getQualifiedClassName(int));

	trace(getQualifiedClassName(String));

	trace(getQualifiedClassName(new flash.utils.ByteArray()));

	trace(getQualifiedClassName(new String()));

	trace(getQualifiedClassName(null));
	trace(getQualifiedClassName(undefined));

	trace(getQualifiedClassName(Base$));
	trace(getQualifiedClassName(new Base$()));
}

normalImport();
avmplusImport();