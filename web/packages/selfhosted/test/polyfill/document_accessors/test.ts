import { injectRuffleAndWait, openTest, playAndMonitor } from "../../utils.js";
import { expect } from "chai";

describe("Document accessor", () => {
    it("loads the test", async () => {
        await openTest(browser, `polyfill/document_accessors`);
    });

    it("Accesses the right content with ruffle", async () => {
        async function setNameAttr(selector: string, value: string) {
            const el = await $(selector);
            await browser.execute(
                (element, val) => {
                    element.setAttribute("name", val);
                },
                el,
                value,
            );
        }

        async function setName(selector: string, value: string) {
            const el = await $(selector);
            await browser.execute(
                (element, val) => {
                    (element as HTMLEmbedElement | HTMLObjectElement).name =
                        val;
                },
                el,
                value,
            );
        }

        async function removeEl(selector: string) {
            const el = await $(selector);
            await browser.execute((element) => {
                element.remove();
            }, el);
        }

        async function getAccessorInfo(name: string) {
            return await browser.execute((name) => {
                const value = (
                    document as unknown as Record<
                        string,
                        HTMLElement | HTMLCollectionOf<HTMLElement>
                    >
                )[name];
                const result = {
                    embeds: 0,
                    objects: 0,
                    length: 0,
                    type: "",
                    isHtmlCollection: false,
                    indexedIds: [] as string[],
                };

                if (!value) {
                    return result;
                }

                if (value instanceof HTMLCollection) {
                    result.isHtmlCollection = true;
                    result.indexedIds = [
                        value[0]?.id ?? "",
                        value[1]?.id ?? "",
                    ];
                }

                if (value instanceof HTMLElement) {
                    result.length = 1;
                    result.type = value.nodeName;
                    if (value.nodeName === "EMBED") {
                        result.embeds = 1;
                    }
                    if (value.nodeName === "OBJECT") {
                        result.objects = 1;
                    }
                    return result;
                }

                if ("length" in value) {
                    result.type = "HTMLCollectionLike";
                    result.length = value.length;
                    for (let i = 0; i < value.length; i++) {
                        const node = value.item(i);
                        if (node?.nodeName === "EMBED") {
                            result.embeds++;
                        }
                        if (node?.nodeName === "OBJECT") {
                            result.objects++;
                        }
                    }
                }

                return result;
            }, name);
        }

        await injectRuffleAndWait(browser);
        await playAndMonitor(
            browser,
            await browser
                .$("#test-container")
                .$("ruffle-embed#emb1")
                .getElement(),
        );
        await playAndMonitor(
            browser,
            await browser
                .$("#test-container")
                .$("ruffle-embed#emb2")
                .getElement(),
        );
        await playAndMonitor(
            browser,
            await browser
                .$("#test-container")
                .$("ruffle-embed#emb3")
                .getElement(),
        );
        await playAndMonitor(
            browser,
            await browser
                .$("#test-container")
                .$("ruffle-object#obj1")
                .getElement(),
        );

        //
        // Before changes
        //
        const fl = await getAccessorInfo("fl");
        expect(fl.type).to.equal("HTMLCollectionLike");
        expect(fl.length).to.equal(4);
        expect(fl.embeds).to.equal(3);
        expect(fl.objects).to.equal(1);
        expect(fl.isHtmlCollection).to.equal(true);
        expect(fl.indexedIds).to.deep.equal(["emb1", "emb2"]);

        //
        // Change emb1.name = "test"
        //
        await setName("#emb1", "test");
        const test1 = await getAccessorInfo("test");
        const fl1 = await getAccessorInfo("fl");

        expect(test1.type).to.equal("EMBED");
        expect(test1.length).to.equal(1);
        expect(test1.embeds).to.equal(1);
        expect(test1.objects).to.equal(0);

        expect(fl1.type).to.equal("HTMLCollectionLike");
        expect(fl1.length).to.equal(3);
        expect(fl1.embeds).to.equal(2);
        expect(fl1.objects).to.equal(1);

        //
        // Change emb2.setAttribute("name", "test")
        //
        await setNameAttr("#emb2", "test");
        const test2 = await getAccessorInfo("test");
        const fl2 = await getAccessorInfo("fl");

        expect(test2.type).to.equal("HTMLCollectionLike");
        expect(test2.length).to.equal(2);
        expect(test2.embeds).to.equal(2);
        expect(test2.objects).to.equal(0);
        expect(test2.isHtmlCollection).to.equal(true);
        expect(test2.indexedIds).to.deep.equal(["emb1", "emb2"]);

        expect(fl2.type).to.equal("HTMLCollectionLike");
        expect(fl2.length).to.equal(2);
        expect(fl2.embeds).to.equal(1);
        expect(fl2.objects).to.equal(1);

        //
        // Move emb2 back to name="fl"
        //
        await setName("#emb2", "fl");
        const test3 = await getAccessorInfo("test");
        const fl3 = await getAccessorInfo("fl");

        expect(test3.type).to.equal("EMBED");
        expect(test3.length).to.equal(1);
        expect(test3.embeds).to.equal(1);
        expect(test3.objects).to.equal(0);

        expect(fl3.type).to.equal("HTMLCollectionLike");
        expect(fl3.length).to.equal(3);
        expect(fl3.embeds).to.equal(2);
        expect(fl3.objects).to.equal(1);

        //
        // Remove emb1
        //
        await removeEl("#emb1");
        const test4 = await getAccessorInfo("test");
        const fl4 = await getAccessorInfo("fl");

        expect(test4.type).to.equal("");
        expect(test4.length).to.equal(0);
        expect(fl4.type).to.equal("HTMLCollectionLike");
        expect(fl4.length).to.equal(3);
        expect(fl4.embeds).to.equal(2);
        expect(fl4.objects).to.equal(1);
    });

    it("Keeps named access live across lifecycle and native-property edge cases", async () => {
        await openTest(browser, "polyfill/document_accessors");
        await injectRuffleAndWait(browser);

        const results = await browser.execute(async () => {
            const namedDocument = document as unknown as Record<
                string,
                unknown
            >;
            const container = document.querySelector(
                "#test-container",
            ) as HTMLElement;
            const first = document.querySelector("#emb1") as HTMLElement;
            const second = document.querySelector("#emb2") as HTMLElement;

            // Capture the native browser behavior using ordinary Flash embed
            // elements, without registering or loading Ruffle elements.
            const nativeDocumentSetName = "nativeDocumentSetBaseline";
            const nativeDocumentSetElement = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeDocumentSetElement.name = nativeDocumentSetName;
            container.appendChild(nativeDocumentSetElement);
            const nativeDocumentSetResult = Reflect.set(
                document,
                nativeDocumentSetName,
                "ignored native document assignment",
            );
            const nativeDocumentValueAfterSetIsElement =
                namedDocument[nativeDocumentSetName] ===
                nativeDocumentSetElement;
            nativeDocumentSetElement.remove();
            const nativeDocumentValueAfterRemoval =
                namedDocument[nativeDocumentSetName] ?? null;
            Reflect.deleteProperty(document, nativeDocumentSetName);

            const nativeCollectionName = "nativeCollectionBaseline";
            const nativeCollectionFirst = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeCollectionFirst.name = nativeCollectionName;
            nativeCollectionFirst.id = "nativeCollectionFirst";
            const nativeCollectionSecond = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeCollectionSecond.name = nativeCollectionName;
            nativeCollectionSecond.id = "nativeCollectionSecond";
            container.append(nativeCollectionFirst, nativeCollectionSecond);
            const nativeCollection = namedDocument[
                nativeCollectionName
            ] as HTMLCollectionOf<HTMLElement>;
            const nativeCollectionByName =
                nativeCollection as unknown as Record<string, unknown>;
            const nativeCollectionNamedSetResult = Reflect.set(
                nativeCollectionByName,
                nativeCollectionFirst.id,
                "ignored native named assignment",
            );
            const nativeCollectionNamedValueAfterSetIsElement =
                nativeCollectionByName[nativeCollectionFirst.id] ===
                nativeCollectionFirst;
            const nativeCollectionNamedDefineResult = Reflect.defineProperty(
                nativeCollectionByName,
                nativeCollectionSecond.id,
                { value: "ignored native named definition" },
            );
            const nativeCollectionNamedValueAfterDefineIsElement =
                nativeCollectionByName[nativeCollectionSecond.id] ===
                nativeCollectionSecond;
            const nativeCollectionIndexedSetResult = Reflect.set(
                nativeCollection,
                "0",
                "ignored native indexed assignment",
            );
            const nativeCollectionIndexedValueAfterSetIsElement =
                nativeCollection[0] === nativeCollectionFirst;
            const nativeCollectionIndexedDefineResult = Reflect.defineProperty(
                nativeCollection,
                "1",
                { value: "ignored native indexed definition" },
            );
            const nativeCollectionIndexedValueAfterDefineIsElement =
                nativeCollection[1] === nativeCollectionSecond;
            nativeCollectionFirst.remove();
            nativeCollectionSecond.remove();
            const nativeCollectionNamedValueAfterRemoval =
                nativeCollectionByName[nativeCollectionFirst.id] ?? null;
            const nativeCollectionIndexedValueAfterRemoval =
                nativeCollection[0] ?? null;
            Reflect.deleteProperty(document, nativeCollectionName);

            const nativeNumericExpandoName = "nativeNumericExpandoBaseline";
            const nativeNumericFirst = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeNumericFirst.name = nativeNumericExpandoName;
            const nativeNumericSecond = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeNumericSecond.name = nativeNumericExpandoName;
            container.append(nativeNumericFirst, nativeNumericSecond);
            const nativeNumericCollection = namedDocument[
                nativeNumericExpandoName
            ] as HTMLCollectionOf<HTMLElement>;
            const nativeNumericCollectionByName =
                nativeNumericCollection as unknown as Record<string, unknown>;
            const nativeNumericSetResult = Reflect.set(
                nativeNumericCollection,
                "12",
                "numeric expando",
            );
            const nativeNumericValueAfterSet =
                nativeNumericCollectionByName["12"] ?? null;
            const nativeNumericDefineResult = Reflect.defineProperty(
                nativeNumericCollection,
                "13",
                { value: "defined numeric expando", configurable: true },
            );
            const nativeNumericValueAfterDefine =
                nativeNumericCollectionByName["13"] ?? null;
            const nativeNumericDeleteResult = Reflect.deleteProperty(
                nativeNumericCollection,
                "12",
            );
            const nativeNumericHasAfterDelete = Reflect.has(
                nativeNumericCollection,
                "12",
            );
            nativeNumericFirst.remove();
            nativeNumericSecond.remove();
            Reflect.deleteProperty(document, nativeNumericExpandoName);

            const nativeOwnPropertyName = "nativeOwnPropertyBaseline";
            const nativeOwnPropertyValue = "page value";
            namedDocument[nativeOwnPropertyName] = nativeOwnPropertyValue;
            const nativeOwnPropertyEmbed = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeOwnPropertyEmbed.name = nativeOwnPropertyName;
            container.appendChild(nativeOwnPropertyEmbed);
            const nativeDocumentOverridesOwnProperty =
                namedDocument[nativeOwnPropertyName] === nativeOwnPropertyEmbed;
            nativeOwnPropertyEmbed.remove();
            const nativeOwnPropertyRestored =
                namedDocument[nativeOwnPropertyName] === nativeOwnPropertyValue;
            Reflect.deleteProperty(document, nativeOwnPropertyName);

            const nativeImageIdBaselineName = "nativeImageIdBaseline";
            const nativeImageIdBaseline = document.createElement("img");
            nativeImageIdBaseline.id = nativeImageIdBaselineName;
            container.appendChild(nativeImageIdBaseline);
            const nativeImageIdAloneIsImage =
                namedDocument[nativeImageIdBaselineName] ===
                nativeImageIdBaseline;
            const nativeImageIdBaselineEmbed = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeImageIdBaselineEmbed.type = "application/x-shockwave-flash";
            nativeImageIdBaselineEmbed.name = nativeImageIdBaselineName;
            container.appendChild(nativeImageIdBaselineEmbed);
            const nativeImageIdBaselineCollision =
                namedDocument[nativeImageIdBaselineName];
            const nativeImageIdBaselineIsCollection =
                nativeImageIdBaselineCollision instanceof HTMLCollection;
            const nativeImageIdBaselineIncludesBoth =
                nativeImageIdBaselineIsCollection &&
                Array.from(
                    nativeImageIdBaselineCollision as HTMLCollection,
                )[0] === nativeImageIdBaseline &&
                Array.from(
                    nativeImageIdBaselineCollision as HTMLCollection,
                )[1] === nativeImageIdBaselineEmbed;
            const nativeImageIdBaselineRemainsImage =
                nativeImageIdBaselineCollision === nativeImageIdBaseline;
            nativeImageIdBaseline.remove();
            const nativeImageIdBaselineEmbedVisibleAfterImageRemoval =
                namedDocument[nativeImageIdBaselineName] ===
                nativeImageIdBaselineEmbed;
            nativeImageIdBaselineEmbed.remove();
            Reflect.deleteProperty(document, nativeImageIdBaselineName);

            const nativeImageIdAndNameBaselineName =
                "nativeImageIdAndNameBaseline";
            const nativeImageIdAndNameBaseline = document.createElement("img");
            nativeImageIdAndNameBaseline.id = nativeImageIdAndNameBaselineName;
            nativeImageIdAndNameBaseline.name = "nativeImageIdAndNameOtherName";
            container.appendChild(nativeImageIdAndNameBaseline);
            const nativeImageIdAndNameAloneIsImage =
                namedDocument[nativeImageIdAndNameBaselineName] ===
                nativeImageIdAndNameBaseline;
            const nativeImageIdAndNameBaselineEmbed = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeImageIdAndNameBaselineEmbed.type =
                "application/x-shockwave-flash";
            nativeImageIdAndNameBaselineEmbed.name =
                nativeImageIdAndNameBaselineName;
            container.appendChild(nativeImageIdAndNameBaselineEmbed);
            const nativeImageIdAndNameCollision =
                namedDocument[nativeImageIdAndNameBaselineName];
            const nativeImageIdAndNameCollisionIsCollection =
                nativeImageIdAndNameCollision instanceof HTMLCollection;
            const nativeImageIdAndNameCollisionIncludesBoth =
                nativeImageIdAndNameCollisionIsCollection &&
                Array.from(
                    nativeImageIdAndNameCollision as HTMLCollection,
                )[0] === nativeImageIdAndNameBaseline &&
                Array.from(
                    nativeImageIdAndNameCollision as HTMLCollection,
                )[1] === nativeImageIdAndNameBaselineEmbed;
            const nativeImageIdAndNameCollisionRemainsImage =
                nativeImageIdAndNameCollision === nativeImageIdAndNameBaseline;
            nativeImageIdAndNameBaseline.remove();
            const nativeImageIdAndNameEmbedVisibleAfterImageRemoval =
                namedDocument[nativeImageIdAndNameBaselineName] ===
                nativeImageIdAndNameBaselineEmbed;
            nativeImageIdAndNameBaselineEmbed.remove();
            Reflect.deleteProperty(document, nativeImageIdAndNameBaselineName);

            const nativeNestedFlashName = "nativeNestedFlashMovie";
            const nativeNestedFlashObject = document.createElement(
                "object",
            ) as HTMLObjectElement;
            nativeNestedFlashObject.id = nativeNestedFlashName;
            nativeNestedFlashObject.type = "application/x-shockwave-flash";
            nativeNestedFlashObject.data = "/test_assets/example.swf";
            const nativeNestedFlashEmbed = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeNestedFlashEmbed.name = nativeNestedFlashName;
            nativeNestedFlashEmbed.type = "application/x-shockwave-flash";
            nativeNestedFlashEmbed.src = "/test_assets/example.swf";
            nativeNestedFlashObject.appendChild(nativeNestedFlashEmbed);
            container.appendChild(nativeNestedFlashObject);
            const nativeNestedFlashValue = namedDocument[nativeNestedFlashName];
            const nativeNestedFlashIsCollection =
                nativeNestedFlashValue instanceof HTMLCollection;
            const nativeNestedFlashIncludesObjectAndEmbed =
                nativeNestedFlashIsCollection &&
                Array.from(nativeNestedFlashValue as HTMLCollection)[0] ===
                    nativeNestedFlashObject &&
                Array.from(nativeNestedFlashValue as HTMLCollection)[1] ===
                    nativeNestedFlashEmbed;
            const nativeNestedFlashCollection = nativeNestedFlashIsCollection
                ? (nativeNestedFlashValue as HTMLCollectionOf<HTMLElement>)
                : null;
            const nativeNestedFlashNamedItem =
                nativeNestedFlashCollection?.namedItem(nativeNestedFlashName);
            // This records browser DOM behavior; CI does not run Flash Player.
            const nativeNestedFlashNamedProperty = Reflect.get(
                nativeNestedFlashCollection ?? {},
                nativeNestedFlashName,
            );
            const nativeNestedFlashIsObject =
                nativeNestedFlashValue === nativeNestedFlashObject;
            const nativeNestedFlashIsEmbed =
                nativeNestedFlashValue === nativeNestedFlashEmbed;
            const nativeNestedFlashObjectIdIsExposed =
                namedDocument[nativeNestedFlashObject.id] ===
                nativeNestedFlashObject;
            const nativeNestedFlashEmbedNameIsExposed =
                namedDocument[nativeNestedFlashEmbed.name] ===
                nativeNestedFlashEmbed;
            nativeNestedFlashObject.remove();
            Reflect.deleteProperty(document, nativeNestedFlashName);

            const nativeOverrideName = "nativeOverrideBaseline";
            const nativeOverrideFirst = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeOverrideFirst.name = nativeOverrideName;
            const nativeOverrideSecond = document.createElement(
                "embed",
            ) as HTMLEmbedElement;
            nativeOverrideSecond.name = nativeOverrideName;
            container.append(nativeOverrideFirst, nativeOverrideSecond);
            const nativeOverrideToken = {};
            let nativeDocumentNamedPropertyCanBeOverridden = false;
            try {
                Object.defineProperty(document, nativeOverrideName, {
                    get: () => nativeOverrideToken,
                    configurable: true,
                    enumerable: true,
                });
                nativeDocumentNamedPropertyCanBeOverridden =
                    namedDocument[nativeOverrideName] === nativeOverrideToken;
            } catch {
                // Some browsers reject overriding their native named property.
            }
            nativeOverrideFirst.remove();
            nativeOverrideSecond.remove();
            Reflect.deleteProperty(document, nativeOverrideName);

            const nativeNestedFlashBehavior = {
                isCollection: nativeNestedFlashIsCollection,
                includesObjectAndEmbed: nativeNestedFlashIncludesObjectAndEmbed,
                namedItemIsObject:
                    nativeNestedFlashNamedItem === nativeNestedFlashObject,
                namedItemIsEmbed:
                    nativeNestedFlashNamedItem === nativeNestedFlashEmbed,
                namedPropertyIsObject:
                    nativeNestedFlashNamedProperty === nativeNestedFlashObject,
                namedPropertyIsEmbed:
                    nativeNestedFlashNamedProperty === nativeNestedFlashEmbed,
                isObject: nativeNestedFlashIsObject,
                isEmbed: nativeNestedFlashIsEmbed,
                objectIdIsExposed: nativeNestedFlashObjectIdIsExposed,
                embedNameIsExposed: nativeNestedFlashEmbedNameIsExposed,
            };

            const nativeBehavior = {
                documentSetResult: nativeDocumentSetResult,
                documentValueAfterSetIsElement:
                    nativeDocumentValueAfterSetIsElement,
                documentValueAfterRemoval: nativeDocumentValueAfterRemoval,
                collectionNamedSetResult: nativeCollectionNamedSetResult,
                collectionNamedDefineResult: nativeCollectionNamedDefineResult,
                collectionIndexedSetResult: nativeCollectionIndexedSetResult,
                collectionIndexedDefineResult:
                    nativeCollectionIndexedDefineResult,
                collectionNamedValueAfterSetIsElement:
                    nativeCollectionNamedValueAfterSetIsElement,
                collectionNamedValueAfterDefineIsElement:
                    nativeCollectionNamedValueAfterDefineIsElement,
                collectionIndexedValueAfterSetIsElement:
                    nativeCollectionIndexedValueAfterSetIsElement,
                collectionIndexedValueAfterDefineIsElement:
                    nativeCollectionIndexedValueAfterDefineIsElement,
                collectionNamedValueAfterRemoval:
                    nativeCollectionNamedValueAfterRemoval,
                collectionIndexedValueAfterRemoval:
                    nativeCollectionIndexedValueAfterRemoval,
                overridesOwnProperty: nativeDocumentOverridesOwnProperty,
                restoresOwnProperty: nativeOwnPropertyRestored,
                canOverrideNativeProperty:
                    nativeDocumentNamedPropertyCanBeOverridden,
                numericSetResult: nativeNumericSetResult,
                numericValueAfterSet: nativeNumericValueAfterSet,
                numericDefineResult: nativeNumericDefineResult,
                numericValueAfterDefine: nativeNumericValueAfterDefine,
                numericDeleteResult: nativeNumericDeleteResult,
                numericHasAfterDelete: nativeNumericHasAfterDelete,
                imageIdAloneIsImage: nativeImageIdAloneIsImage,
                imageIdCollisionIsCollection: nativeImageIdBaselineIsCollection,
                imageIdCollisionIncludesBoth: nativeImageIdBaselineIncludesBoth,
                imageIdCollisionRemainsImage: nativeImageIdBaselineRemainsImage,
                imageIdEmbedVisibleAfterImageRemoval:
                    nativeImageIdBaselineEmbedVisibleAfterImageRemoval,
                imageIdAndNameAloneIsImage: nativeImageIdAndNameAloneIsImage,
                imageIdAndNameCollisionIsCollection:
                    nativeImageIdAndNameCollisionIsCollection,
                imageIdAndNameCollisionIncludesBoth:
                    nativeImageIdAndNameCollisionIncludesBoth,
                imageIdAndNameCollisionRemainsImage:
                    nativeImageIdAndNameCollisionRemainsImage,
                imageIdAndNameEmbedVisibleAfterImageRemoval:
                    nativeImageIdAndNameEmbedVisibleAfterImageRemoval,
            };

            const collection = namedDocument[
                "fl"
            ] as HTMLCollectionOf<HTMLElement>;
            const namedCollection = collection as unknown as Record<
                string,
                unknown
            >;
            const namedPropertyEmb1 = (
                namedCollection["emb1"] as HTMLElement | undefined
            )?.id;
            const namedPropertyPresent = "emb1" in collection;
            const missingNamedPropertyPresent =
                "missingNamedProperty" in collection;
            const emptyNamedItemIsNull = collection.namedItem("") === null;
            const collectionEnumerableKeys = Object.keys(collection);
            const indexedPropertyDescriptor = Object.getOwnPropertyDescriptor(
                collection,
                "0",
            );
            const namedPropertyDescriptor = Object.getOwnPropertyDescriptor(
                collection,
                "emb1",
            );
            const lengthIsOwnProperty =
                Object.getOwnPropertyDescriptor(collection, "length") !==
                undefined;
            const indexedSetResult = Reflect.set(
                collection,
                "0",
                "overwritten",
            );
            const indexedDefineResult = Reflect.defineProperty(
                collection,
                "0",
                { value: "overwritten" },
            );
            const indexedDeleteRejected = !Reflect.deleteProperty(
                collection,
                "0",
            );
            const namedSetResult = Reflect.set(
                namedCollection,
                "emb1",
                "overwritten",
            );
            const namedDefineResult = Reflect.defineProperty(
                namedCollection,
                "emb1",
                { value: "overwritten" },
            );
            const namedDeleteRejected = !Reflect.deleteProperty(
                namedCollection,
                "emb1",
            );
            const preventExtensionsRejected =
                !Reflect.preventExtensions(collection);
            const collectionRemainsExtensible =
                Reflect.isExtensible(collection);
            const indexedValueAfterPropertyOperations = collection[0]?.id;
            const namedValueAfterPropertyOperations = (
                namedCollection["emb1"] as HTMLElement | undefined
            )?.id;
            const expandoSetSucceeded = Reflect.set(
                namedCollection,
                "ruffleExpando",
                "page value",
            );
            const expandoValue = namedCollection["ruffleExpando"];
            const expandoIsEnumerable =
                Object.keys(collection).includes("ruffleExpando");
            const expandoDeleted = Reflect.deleteProperty(
                namedCollection,
                "ruffleExpando",
            );
            const numericExpandoSetSucceeded = Reflect.set(
                namedCollection,
                "12",
                "numeric expando",
            );
            const numericExpandoValue = namedCollection["12"];
            const numericDefineResult = Reflect.defineProperty(
                namedCollection,
                "13",
                { value: "defined numeric expando", configurable: true },
            );
            const numericDefinedExpandoValue = namedCollection["13"];
            const numericExpandoDeleteSucceeded = Reflect.deleteProperty(
                namedCollection,
                "12",
            );
            const numericExpandoRemainsAfterDelete = Reflect.has(
                collection,
                "12",
            );
            const numericNamedElement = document.createElement(
                "ruffle-object",
            ) as HTMLElement;
            numericNamedElement.id = "99";
            numericNamedElement.setAttribute("name", "fl");
            container.appendChild(numericNamedElement);
            const numericNamedItemMatched =
                collection.namedItem("99") === numericNamedElement;
            const numericNamedPropertyIsHidden =
                namedCollection["99"] === undefined && !("99" in collection);
            const numericNamedPropertyIsNotOwnKey =
                !Reflect.ownKeys(collection).includes("99");
            numericNamedElement.remove();
            const orderBefore = [collection[0]?.id, collection[1]?.id];
            container.insertBefore(second, first);
            const orderAfterMove = [collection[0]?.id, collection[1]?.id];
            container.insertBefore(first, second);
            const namedItemById = collection.namedItem("obj1")?.id;

            const shadowHost = document.createElement("div");
            const shadowRoot = shadowHost.attachShadow({ mode: "open" });
            container.appendChild(shadowHost);
            const shadowOnlyEmbed = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            shadowOnlyEmbed.setAttribute("name", "shadowDocumentAccessor");
            shadowRoot.appendChild(shadowOnlyEmbed);
            shadowRoot.appendChild(first);
            const polyfillMovedIntoShadowExcluded =
                !Array.from(collection).includes(first);
            const shadowRootElementExcluded =
                namedDocument["shadowDocumentAccessor"] === undefined;
            container.insertBefore(first, second);
            shadowHost.remove();

            const nativeImage = document.createElement("img");
            nativeImage.id = "imageNamedById";
            nativeImage.setAttribute("name", "legacyImageName");
            container.appendChild(nativeImage);
            const nativeImageNamedAccessBeforeEmbed =
                namedDocument["imageNamedById"];
            const imageEmbed = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            imageEmbed.setAttribute("name", "imageNamedById");
            container.appendChild(imageEmbed);
            const imageNamedById = namedDocument["imageNamedById"] as
                HTMLElement | HTMLCollectionOf<HTMLElement> | undefined;
            const nativeImageIdAccessWasMerged =
                imageNamedById instanceof HTMLCollection &&
                imageNamedById.length === 2 &&
                Array.from(imageNamedById)[0] === nativeImage &&
                Array.from(imageNamedById)[1] === imageEmbed;
            const nativeImageIdAccessRemainsNative =
                nativeImageNamedAccessBeforeEmbed === nativeImage &&
                imageNamedById === nativeImage;
            const nativeImageNameAccessor =
                namedDocument["legacyImageName"] === nativeImage;
            nativeImage.remove();
            await new Promise<void>((resolve) => setTimeout(resolve, 0));
            const ruffleAccessorInstalledAfterImageRemoval =
                namedDocument["imageNamedById"] === imageEmbed;
            imageEmbed.remove();

            const nativeImageIdOnly = document.createElement("img");
            nativeImageIdOnly.id = "nativeImageIdOnly";
            container.appendChild(nativeImageIdOnly);
            const nativeImageIdOnlyEmbed = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            nativeImageIdOnlyEmbed.setAttribute("name", "nativeImageIdOnly");
            container.appendChild(nativeImageIdOnlyEmbed);
            const nativeImageIdOnlyValue = namedDocument[
                "nativeImageIdOnly"
            ] as HTMLElement | HTMLCollectionOf<HTMLElement> | undefined;
            const nativeImageIdOnlyWasMerged =
                nativeImageIdOnlyValue instanceof HTMLCollection &&
                Array.from(nativeImageIdOnlyValue)[0] === nativeImageIdOnly &&
                Array.from(nativeImageIdOnlyValue)[1] ===
                    nativeImageIdOnlyEmbed;
            const nativeImageIdOnlyRemainsNative =
                nativeImageIdOnlyValue === nativeImageIdOnly;
            nativeImageIdOnly.remove();
            await new Promise<void>((resolve) => setTimeout(resolve, 0));
            const nativeImageIdOnlyAccessorAfterRemoval =
                namedDocument["nativeImageIdOnly"] === nativeImageIdOnlyEmbed;
            nativeImageIdOnlyEmbed.remove();

            const nativeEmbed = document.createElement("embed");
            nativeEmbed.setAttribute("name", "fl");
            container.appendChild(nativeEmbed);
            const mixedCollection = collection;
            const mixedLength = mixedCollection.length;
            const includesNativeElement =
                Array.from(mixedCollection).includes(nativeEmbed);
            nativeEmbed.remove();

            const object = namedDocument["obj1"];
            const objectIdInitiallyRegistered =
                object === document.querySelector("#obj1");

            const pending = document.createElement(
                "ruffle-embed",
            ) as HTMLElement & {
                load: (
                    options: unknown,
                    isPolyfillElement?: boolean,
                ) => Promise<void>;
            };
            let finishLoad: (() => void) | undefined;
            pending.load = () =>
                new Promise<void>((resolve) => {
                    finishLoad = resolve;
                });
            pending.setAttribute("name", "pendingDocumentAccessor");
            pending.setAttribute("src", "/test_assets/example.swf");
            container.appendChild(pending);
            const registeredBeforeLoadCompletes =
                namedDocument["pendingDocumentAccessor"] === pending;
            pending.remove();
            const removedBeforeLoadCompletes =
                namedDocument["pendingDocumentAccessor"] === undefined;
            finishLoad?.();
            await Promise.resolve();
            await Promise.resolve();
            const notReRegisteredAfterLoad =
                namedDocument["pendingDocumentAccessor"] === undefined;

            const objectWithoutName = document.createElement(
                "ruffle-object",
            ) as HTMLElement;
            objectWithoutName.id = "objectIdOnly";
            container.appendChild(objectWithoutName);
            const objectIdRegistered =
                namedDocument["objectIdOnly"] === objectWithoutName;
            objectWithoutName.id = "objectIdChanged";
            const objectIdUpdated =
                namedDocument["objectIdOnly"] === undefined &&
                namedDocument["objectIdChanged"] === objectWithoutName;
            objectWithoutName.remove();

            const namelessAfterRemoval = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            namelessAfterRemoval.setAttribute("name", "removedNameAttribute");
            container.appendChild(namelessAfterRemoval);
            const nameWasRegistered =
                namedDocument["removedNameAttribute"] === namelessAfterRemoval;
            namelessAfterRemoval.removeAttribute("name");
            const nameAttributeStayedRemoved =
                !namelessAfterRemoval.hasAttribute("name");
            const accessorWasRemoved =
                namedDocument["removedNameAttribute"] === undefined;
            namelessAfterRemoval.remove();

            const nativeIframe = document.createElement("iframe");
            nativeIframe.name = "nativeIframeCollision";
            container.appendChild(nativeIframe);
            const nativeIframeWindow = nativeIframe.contentWindow;
            const nativeIframeNamedAccessInitiallyPreserved =
                namedDocument["nativeIframeCollision"] === nativeIframeWindow;
            const iframeCollisionEmbed = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            iframeCollisionEmbed.setAttribute("name", "nativeIframeCollision");
            container.appendChild(iframeCollisionEmbed);
            const iframeCollisionValue = namedDocument["nativeIframeCollision"];
            const nativeIframeNamedAccessMerged =
                iframeCollisionValue instanceof HTMLCollection &&
                iframeCollisionValue.length === 2 &&
                Array.from(iframeCollisionValue)[0] === nativeIframe &&
                Array.from(iframeCollisionValue)[1] === iframeCollisionEmbed;
            const nativeIframeAccessRemainsNative =
                iframeCollisionValue === nativeIframeWindow;
            // Keep the iframe collision check separate from accessor
            // recovery: browsers may retain a browsing-context name after
            // the iframe's name attribute changes.
            nativeIframe.remove();
            iframeCollisionEmbed.remove();

            const originalCreateElement = document.createElement;
            const createElementCollision = document.createElement(
                "ruffle-embed",
            ) as HTMLElement;
            createElementCollision.setAttribute("name", "createElement");
            container.appendChild(createElementCollision);
            const nativeMethodWasShadowed =
                namedDocument["createElement"] === createElementCollision;
            createElementCollision.remove();
            const nativeMethodWasRestored =
                document.createElement === originalCreateElement;

            const userDefinedName = "ruffleUserDefinedDocumentProperty";
            namedDocument[userDefinedName] = "page value";
            const userDefinedCollision = originalCreateElement.call(
                document,
                "ruffle-embed",
            ) as HTMLElement;
            userDefinedCollision.setAttribute("name", userDefinedName);
            container.appendChild(userDefinedCollision);
            const userPropertyWasPreserved =
                namedDocument[userDefinedName] === "page value";
            userDefinedCollision.remove();
            const userPropertySurvivedRemoval =
                namedDocument[userDefinedName] === "page value";
            Reflect.deleteProperty(document, userDefinedName);

            const assignmentName = "ruffleAssignedDocumentProperty";
            const assignmentElement = originalCreateElement.call(
                document,
                "ruffle-embed",
            ) as HTMLElement;
            assignmentElement.setAttribute("name", assignmentName);
            container.appendChild(assignmentElement);
            const assignmentElementInitiallyVisible =
                namedDocument[assignmentName] === assignmentElement;
            const assignmentSucceeded = Reflect.set(
                namedDocument,
                assignmentName,
                "page value",
            );
            const assignmentValueVisibleImmediately =
                namedDocument[assignmentName] === assignmentElement;
            assignmentElement.remove();
            const assignmentValueAfterRemoval = namedDocument[assignmentName];

            const reassignedElement = originalCreateElement.call(
                document,
                "ruffle-embed",
            ) as HTMLElement;
            reassignedElement.setAttribute("name", assignmentName);
            container.appendChild(reassignedElement);
            const reassignedElementShadowedByExpando =
                namedDocument[assignmentName] === "page value";
            reassignedElement.remove();
            const assignmentValueAfterSecondRemoval =
                namedDocument[assignmentName];

            return {
                orderBefore,
                orderAfterMove,
                namedPropertyEmb1,
                namedPropertyPresent,
                missingNamedPropertyPresent,
                emptyNamedItemIsNull,
                collectionEnumerableKeys,
                indexedPropertyDescriptor: indexedPropertyDescriptor
                    ? {
                          enumerable: indexedPropertyDescriptor.enumerable,
                          writable: indexedPropertyDescriptor.writable,
                          configurable: indexedPropertyDescriptor.configurable,
                      }
                    : null,
                namedPropertyDescriptor: namedPropertyDescriptor
                    ? {
                          enumerable: namedPropertyDescriptor.enumerable,
                          writable: namedPropertyDescriptor.writable,
                          configurable: namedPropertyDescriptor.configurable,
                      }
                    : null,
                lengthIsOwnProperty,
                nativeBehavior,
                nativeNestedFlashBehavior,
                indexedSetResult,
                indexedDefineResult,
                indexedDeleteRejected,
                namedSetResult,
                namedDefineResult,
                namedDeleteRejected,
                preventExtensionsRejected,
                collectionRemainsExtensible,
                indexedValueAfterPropertyOperations,
                namedValueAfterPropertyOperations,
                expandoSetSucceeded,
                expandoValue,
                expandoIsEnumerable,
                expandoDeleted,
                numericNamedItemMatched,
                numericNamedPropertyIsHidden,
                numericNamedPropertyIsNotOwnKey,
                numericExpandoSetSucceeded,
                numericExpandoValue,
                numericDefineResult,
                numericDefinedExpandoValue,
                numericExpandoDeleteSucceeded,
                numericExpandoRemainsAfterDelete,
                nativeIframeNamedAccessInitiallyPreserved,
                nativeIframeNamedAccessMerged,
                nativeIframeAccessRemainsNative,
                polyfillMovedIntoShadowExcluded,
                shadowRootElementExcluded,
                nativeImageIdAccessWasMerged,
                nativeImageIdAccessRemainsNative,
                nativeImageNameAccessor,
                nativeImageIdOnlyWasMerged,
                nativeImageIdOnlyRemainsNative,
                nativeImageIdOnlyAccessorAfterRemoval,
                ruffleAccessorInstalledAfterImageRemoval,
                namedItemById,
                mixedLength,
                includesNativeElement,
                objectIdInitiallyRegistered,
                registeredBeforeLoadCompletes,
                removedBeforeLoadCompletes,
                notReRegisteredAfterLoad,
                objectIdRegistered,
                objectIdUpdated,
                nameWasRegistered,
                nameAttributeStayedRemoved,
                accessorWasRemoved,
                nativeMethodWasShadowed,
                nativeMethodWasRestored,
                userPropertyWasPreserved,
                userPropertySurvivedRemoval,
                assignmentElementInitiallyVisible,
                assignmentSucceeded,
                assignmentValueVisibleImmediately,
                assignmentValueAfterRemoval,
                reassignedElementShadowedByExpando,
                assignmentValueAfterSecondRemoval,
            };
        });

        console.log(
            "[native nested Flash object/embed baseline]",
            JSON.stringify(results.nativeNestedFlashBehavior),
        );

        expect(results.orderBefore).to.deep.equal(["emb1", "emb2"]);
        expect(results.namedPropertyEmb1).to.equal("emb1");
        expect(results.namedPropertyPresent).to.equal(true);
        expect(results.missingNamedPropertyPresent).to.equal(false);
        expect(results.emptyNamedItemIsNull).to.equal(true);
        expect(results.collectionEnumerableKeys).to.deep.equal([
            "0",
            "1",
            "2",
            "3",
        ]);
        expect(results.indexedPropertyDescriptor).to.deep.equal({
            enumerable: true,
            writable: false,
            configurable: true,
        });
        expect(results.namedPropertyDescriptor).to.deep.equal({
            enumerable: false,
            writable: false,
            configurable: true,
        });
        expect(results.lengthIsOwnProperty).to.equal(false);
        expect(results.indexedSetResult).to.equal(
            results.nativeBehavior.collectionIndexedSetResult,
        );
        expect(results.indexedDefineResult).to.equal(
            results.nativeBehavior.collectionIndexedDefineResult,
        );
        expect(results.indexedDeleteRejected).to.equal(true);
        expect(results.namedSetResult).to.equal(
            results.nativeBehavior.collectionNamedSetResult,
        );
        expect(results.namedDefineResult).to.equal(
            results.nativeBehavior.collectionNamedDefineResult,
        );
        expect(results.namedDeleteRejected).to.equal(true);
        expect(results.preventExtensionsRejected).to.equal(true);
        expect(results.collectionRemainsExtensible).to.equal(true);
        expect(results.indexedValueAfterPropertyOperations).to.equal("emb1");
        expect(results.namedValueAfterPropertyOperations).to.equal("emb1");
        expect(results.nativeBehavior.documentValueAfterSetIsElement).to.equal(
            true,
        );
        expect(results.nativeBehavior.documentValueAfterRemoval).to.equal(null);
        expect(
            results.nativeBehavior.collectionNamedValueAfterSetIsElement,
        ).to.equal(true);
        expect(
            results.nativeBehavior.collectionNamedValueAfterDefineIsElement,
        ).to.equal(true);
        expect(
            results.nativeBehavior.collectionIndexedValueAfterSetIsElement,
        ).to.equal(true);
        expect(
            results.nativeBehavior.collectionIndexedValueAfterDefineIsElement,
        ).to.equal(true);
        expect(
            results.nativeBehavior.collectionNamedValueAfterRemoval,
        ).to.equal(null);
        expect(
            results.nativeBehavior.collectionIndexedValueAfterRemoval,
        ).to.equal(null);
        expect(results.nativeBehavior.restoresOwnProperty).to.equal(
            !results.nativeBehavior.overridesOwnProperty,
        );
        expect(results.expandoSetSucceeded).to.equal(true);
        expect(results.expandoValue).to.equal("page value");
        expect(results.expandoIsEnumerable).to.equal(true);
        expect(results.expandoDeleted).to.equal(true);
        expect(results.numericNamedItemMatched).to.equal(true);
        expect(results.numericNamedPropertyIsHidden).to.equal(true);
        expect(results.numericNamedPropertyIsNotOwnKey).to.equal(true);
        expect(results.numericExpandoSetSucceeded).to.equal(
            results.nativeBehavior.numericSetResult,
        );
        expect(results.numericExpandoValue ?? null).to.equal(
            results.nativeBehavior.numericValueAfterSet,
        );
        expect(results.numericDefineResult).to.equal(
            results.nativeBehavior.numericDefineResult,
        );
        expect(results.numericDefinedExpandoValue ?? null).to.equal(
            results.nativeBehavior.numericValueAfterDefine,
        );
        expect(results.numericExpandoDeleteSucceeded).to.equal(
            results.nativeBehavior.numericDeleteResult,
        );
        expect(results.numericExpandoRemainsAfterDelete).to.equal(
            results.nativeBehavior.numericHasAfterDelete,
        );
        expect(results.nativeIframeNamedAccessInitiallyPreserved).to.equal(
            true,
        );
        expect(results.nativeIframeNamedAccessMerged).to.equal(
            results.nativeBehavior.canOverrideNativeProperty,
        );
        expect(results.nativeIframeAccessRemainsNative).to.equal(
            !results.nativeBehavior.canOverrideNativeProperty,
        );
        expect(results.polyfillMovedIntoShadowExcluded).to.equal(true);
        expect(results.shadowRootElementExcluded).to.equal(true);
        expect(results.nativeNestedFlashBehavior.isCollection).to.equal(true);
        expect(
            results.nativeNestedFlashBehavior.includesObjectAndEmbed,
        ).to.equal(true);
        expect(results.nativeNestedFlashBehavior.namedItemIsObject).to.equal(
            true,
        );
        expect(
            results.nativeNestedFlashBehavior.namedPropertyIsObject,
        ).to.equal(true);
        expect(results.nativeNestedFlashBehavior.namedPropertyIsEmbed).to.equal(
            false,
        );
        expect(results.nativeImageIdAccessWasMerged).to.equal(
            results.nativeBehavior.canOverrideNativeProperty,
        );
        expect(results.nativeImageIdAccessRemainsNative).to.equal(
            !results.nativeBehavior.canOverrideNativeProperty,
        );
        expect(results.nativeImageIdOnlyWasMerged).to.equal(
            results.nativeBehavior.imageIdCollisionIncludesBoth,
        );
        expect(results.nativeImageIdOnlyRemainsNative).to.equal(
            results.nativeBehavior.imageIdCollisionRemainsImage,
        );
        expect(results.nativeImageIdOnlyAccessorAfterRemoval).to.equal(
            results.nativeBehavior.imageIdEmbedVisibleAfterImageRemoval,
        );
        expect(results.nativeBehavior.imageIdAloneIsImage).to.equal(false);
        expect(results.nativeBehavior.imageIdAndNameAloneIsImage).to.equal(
            true,
        );
        expect(results.nativeImageIdAccessWasMerged).to.equal(
            results.nativeBehavior.canOverrideNativeProperty &&
                results.nativeBehavior.imageIdAndNameCollisionIncludesBoth,
        );
        expect(results.nativeImageIdAccessRemainsNative).to.equal(
            !results.nativeBehavior.canOverrideNativeProperty,
        );
        expect(results.ruffleAccessorInstalledAfterImageRemoval).to.equal(
            results.nativeBehavior.imageIdAndNameEmbedVisibleAfterImageRemoval,
        );
        expect(results.nativeImageNameAccessor).to.equal(true);
        expect(results.ruffleAccessorInstalledAfterImageRemoval).to.equal(true);
        expect(results.orderAfterMove).to.deep.equal(["emb2", "emb1"]);
        expect(results.namedItemById).to.equal("obj1");
        expect(results.mixedLength).to.equal(5);
        expect(results.includesNativeElement).to.equal(true);
        expect(results.objectIdInitiallyRegistered).to.equal(true);
        expect(results.registeredBeforeLoadCompletes).to.equal(true);
        expect(results.removedBeforeLoadCompletes).to.equal(true);
        expect(results.notReRegisteredAfterLoad).to.equal(true);
        expect(results.objectIdRegistered).to.equal(true);
        expect(results.objectIdUpdated).to.equal(true);
        expect(results.nameWasRegistered).to.equal(true);
        expect(results.nameAttributeStayedRemoved).to.equal(true);
        expect(results.accessorWasRemoved).to.equal(true);
        expect(results.nativeMethodWasShadowed).to.equal(true);
        expect(results.nativeMethodWasRestored).to.equal(true);
        expect(results.userPropertyWasPreserved).to.equal(
            !results.nativeBehavior.overridesOwnProperty,
        );
        expect(results.userPropertySurvivedRemoval).to.equal(
            results.nativeBehavior.restoresOwnProperty,
        );
        expect(results.assignmentElementInitiallyVisible).to.equal(true);
        expect(results.assignmentSucceeded).to.equal(
            results.nativeBehavior.documentSetResult,
        );
        expect(results.assignmentValueVisibleImmediately).to.equal(true);
        expect(results.assignmentValueAfterRemoval).to.equal(undefined);
        expect(results.reassignedElementShadowedByExpando).to.equal(false);
        expect(results.assignmentValueAfterSecondRemoval).to.equal(undefined);
    });
});
