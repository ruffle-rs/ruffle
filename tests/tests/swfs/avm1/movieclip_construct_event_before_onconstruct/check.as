trace("placed label: " + placed.label);
trace("placed def: " + placed.def);
trace("placed count: " + placed.count);
trace("construct event ran: " + placed.constructEventRan);

if (placed.constructEventRan == true && placed.count == 10) {
    trace("MOVIECLIP_CONSTRUCT_EVENT_ORDER_COMPLETE");
} else {
    trace("MOVIECLIP_CONSTRUCT_EVENT_ORDER_FAILED");
}

stop();
