package {
    import flash.display.Sprite;

    // Tests parsing of malformed and unusual XML.
    //
    // Every source is parsed by the constructor of XML. The whole tree is
    // traced for sources which are parsed successfully, as serializing it
    // could hide differences (e.g. between one and two text nodes). Sources
    // from the same group differ in details only, e.g. in where the input ends.
    //
    // A part of the sources is also parsed by XMLList, and by XML with
    // settings which change how comments, processing instructions and
    // whitespace are handled.
    public class Test extends Sprite {
        private static const UNTERMINATED:Array = [
            "<", "< ", "<a", "<a ", "<a/", "<a b", "<a b=", "<a b=\"", "<a b=\"c", "<a b=\"c\"",
            "<a b='c", "<a b='c\"", "<a>", "<a><", "<a></", "<a></a", "<a></a ", "<a>text", "<a><b/>",
            "<!", "<!-", "<!--", "<!-- a", "<!-- a -", "<!-- a --", "<a><!-- a", "<a><!-- </a>",
            "<![", "<![CDATA", "<![CDATA[", "<![CDATA[ a", "<![CDATA[ a ]", "<![CDATA[ a ]]",
            "<a><![CDATA[ a", "<a><![CDATA[</a>",
            "<?", "<?a", "<?a b", "<?a b ?", "<a><?a b", "<a><?a b ></a>",
            "<?xml", "<?xml version=\"1.0\"", "<?xml version=\"1.0\" ?", "<?xml version=\"1.0\" ><a/>",
            "<!DOCTYPE", "<!DOCTYPE a", "<!DOCTYPE a [", "<!DOCTYPE a [ <!ELEMENT a ANY>",
            "<!DOCTYPE a [ <!ELEMENT a ANY> ]"
        ];

        private static const TAGS:Array = [
            "<>", "</>", "<a></>", "< a/>", "<a / >", "<a//>", "<a/ >", "<a></ a>", "<a></a></a>",
            "</a>", "<a/></a>", "<a/></b>", "<a></b></a>", "<a><b></a></b>", "<a><b></a>",
            "<1/>", "<-a/>", "<.a/>", "<_a/>", "<a1-._/>", "<a!/>", "<a$/>", "<\u0105/>", "<a<b/>",
            "<a<b></a<b>", "<a>></a>", "<a>]]></a>", "<a\n/>", "<a\tb='c'/>"
        ];

        private static const ATTRIBUTES:Array = [
            "<a b/>", "<a b c='d'/>", "<a b=c/>", "<a b=/>", "<a =''/>", "<a ='b'/>", "<a 'b'/>",
            "<a b=''/>", "<a b = 'c'/>", "<a b\n=\n'c'/>", "<a b='c'd='e'/>", "<a b='c' b='d'/>",
            "<a b='c' B='d'/>", "<a b='\"'/>", "<a b=\"'\"/>", "<a b='<'/>", "<a b='>'/>",
            "<a b='\n\t'/>", "<a 1='b'/>", "<a b='c' / d='e'/>", "<a b=='c'/>", "<a b='c''/>",
            "<a></a b='c'>"
        ];

        private static const NAMESPACES:Array = [
            "<a:b/>", "<a:b xmlns:a='c'/>", "<a:b xmlns:a='c'></b>", "<a:b xmlns:a='c'></a:b>",
            "<a:b xmlns:a='c'></d:b>", "<b a:c='d'/>", "<b a:c='d' xmlns:a='e'/>", "<:a/>", "<a:/>",
            "<a:b:c xmlns:a='d'/>", "<a xmlns=''/>", "<a xmlns:b=''/>", "<a xmlns:='b'/>",
            "<a xmlns:b='c' xmlns:b='d'/>", "<a xmlns:b='c' xmlns:d='c' b:e='1' d:e='2'/>",
            "<xml:a/>", "<a xml:b='c'/>", "<a xmlns:xml='b'/>", "<xmlns:a/>",
            "<a xmlns:b='c'><b:d/></a>", "<a><b xmlns:c='d'/><c:e/></a>"
        ];

        private static const ENTITIES:Array = [
            "<a>&amp;&lt;&gt;&quot;&apos;</a>", "<a>&</a>", "<a>&;</a>", "<a>&amp</a>", "<a>&foo;</a>",
            "<a>&AMP;</a>", "<a>& amp;</a>", "<a>&nbsp;</a>", "<a>&#65;</a>", "<a>&#x41;</a>",
            "<a>&#X41;</a>", "<a>&#x4g;</a>", "<a>&#;</a>", "<a>&#x;</a>", "<a>&#65</a>", "<a>&#-65;</a>",
            "<a>&#+65;</a>", "<a>&# 65;</a>", "<a>&#065;</a>", "<a>&#65536;</a>", "<a>&#x10FFFF;</a>",
            "<a>&#x110000;</a>", "<a>&#99999999999;</a>", "<a>&#xD800;</a>", "<a>&#1;</a>",
            "<a b='&amp;&lt;'/>", "<a b='&'/>", "<a b='&foo;'/>", "<a b='&#65;'/>", "<a b='&#x;'/>",
            "<a b='&amp'/>", "<a><![CDATA[&amp;&foo;]]></a>", "<a><!--&foo;--></a>"
        ];

        private static const SPECIAL:Array = [
            "<a><!----></a>", "<a><!---></a>", "<a><!--></a>", "<a><!-- a -- b --></a>",
            "<a><!--a---></a>", "<a><! --a--></a>", "<a><!foo></a>", "<!foo><a/>",
            "<a><![CDATA[]]></a>", "<a><![CDATA[]]]></a>", "<a><![CDATA[ ]]> ]]></a>",
            "<a><![cdata[b]]></a>", "<a><![CDATA[b]]><![CDATA[c]]></a>", "<a>b<![CDATA[c]]>d</a>",
            "<a><??></a>", "<a><? b?></a>", "<a><?b?></a>", "<a><?b  c ?></a>", "<a><?b?c?></a>",
            "<a><?xml?></a>", "<a><?xml version='1.0'?></a>", "<a><?xmlb c?></a>",
            "<?xml?><a/>", "<?xml version='9'?><a/>", " <?xml version='1.0'?><a/>",
            "<?xml version='1.0'?><?xml version='1.0'?><a/>", "<?XML version='1.0'?><a/>",
            "<?xml version='1.0' encoding='foo'?><a/>",
            "<!DOCTYPE a><a/>", "<!doctype a><a/>", "<a><!DOCTYPE a></a>", "<a/><!DOCTYPE a>",
            "<!DOCTYPE a [ <!ENTITY b 'c'> ]><a>&b;</a>", "<!DOCTYPE a SYSTEM 'b>c'><a/>",
            "<!DOCTYPE><a/>"
        ];

        private static const TOP_LEVEL:Array = [
            "", " ", "\n", "text", " text ", "&amp;", "&foo;", "]]>", ">", "<a/><b/>", "<a/>text",
            "text<a/>", " <a/> ", "<a/>\n<b/>", "<!--a-->", "<!--a--><a/>", "<a/><!--a-->",
            "<!--a--><!--b-->", "<?a b?>", "<?a b?><a/>", "<a/><?a b?>", "<![CDATA[a]]>",
            "<![CDATA[a]]><a/>", "<![CDATA[]]>", "\uFEFF<a/>", "<?xml version='1.0'?>",
            "<!DOCTYPE a>", "text<!--a-->", "a&amp;b"
        ];

        public function Test() {
            var groups:Object = {
                "unterminated": UNTERMINATED,
                "tags": TAGS,
                "attributes": ATTRIBUTES,
                "namespaces": NAMESPACES,
                "entities": ENTITIES,
                "special": SPECIAL,
                "top level": TOP_LEVEL
            };
            var order:Array = [
                "unterminated", "tags", "attributes", "namespaces", "entities", "special", "top level"
            ];
            for each (var name:String in order) {
                testSources("XML, " + name, groups[name], XML);
            }

            testSources("XMLList, top level", TOP_LEVEL, XMLList);

            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;
            testSources("XML with comments and PIs, special", SPECIAL, XML);
            testSources("XML with comments and PIs, top level", TOP_LEVEL, XML);
            testSources("XMLList with comments and PIs, top level", TOP_LEVEL, XMLList);

            XML.ignoreWhitespace = false;
            testSources("XML with whitespace, top level", TOP_LEVEL, XML);
            testSources("XMLList with whitespace, top level", TOP_LEVEL, XMLList);

            XML.setSettings(XML.defaultSettings());
            trace("// Done");
        }

        private function testSources(name:String, sources:Array, type:Class):void {
            trace("// " + name);
            for each (var source:String in sources) {
                var label:String = quote(source);
                try {
                    var result:* = new type(source);
                    var descriptions:Array = [];
                    for each (var node:XML in result) {
                        descriptions.push(describe(node));
                    }
                    trace(label + " -> " + descriptions.length + ": " + descriptions.join(", "));
                } catch (e:Error) {
                    trace(label + " -> " + Object(e).constructor);
                    trace(e.getStackTrace());
                }
            }
        }

        private static function describe(node:XML):String {
            var kind:String = node.nodeKind();
            if (kind == "text" && node.toXMLString().indexOf("<![CDATA[") == 0) {
                return "cdata " + quote(node.toString());
            }
            if (kind != "element") {
                var name:String = kind == "text" || kind == "comment" ? "" : " " + quote(String(node.name()));
                return kind + name + " " + quote(node.toString());
            }

            var parts:Array = [quote(String(node.name()))];
            for each (var namespace:Namespace in node.namespaceDeclarations()) {
                parts.push("xmlns:" + namespace.prefix + "=" + quote(namespace.uri));
            }
            for each (var attribute:XML in node.attributes()) {
                parts.push("@" + quote(String(attribute.name())) + "=" + quote(attribute.toString()));
            }
            for each (var child:XML in node.children()) {
                parts.push(describe(child));
            }
            return "element(" + parts.join(", ") + ")";
        }

        // Characters which aren't printable are replaced by their codes.
        private static function quote(value:String):String {
            var result:String = "";
            for (var i:int = 0; i < value.length; i++) {
                var code:int = value.charCodeAt(i);
                result += code < 0x20 || code > 0x7E ? "{" + code.toString(16) + "}" : value.charAt(i);
            }
            return "`" + result + "`";
        }
    }
}
