stop();

trace("SWF5 onConstruct calls after unload: " + constructCalls);
if (constructCalls == 0) {
    trace("SWF5_UNLOAD_ONCONSTRUCT_COMPLETE");
} else {
    trace("SWF5_UNLOAD_ONCONSTRUCT_UNEXPECTED");
}
