// Custom compare function that considers strings of equal length equal.
function byLen(a, b) {
	return a.length - b.length;
}

// "aa" and "bb" are duplicates under byLen, so UNIQUESORT must return 0
// and leave the array unmodified.
var a = ["aa", "bb", "c"];
trace('// ["aa", "bb", "c"].sort(byLen, Array.UNIQUESORT)');
trace(a.sort(byLen, Array.UNIQUESORT));
trace(a);
trace("");

// The duplicates only become adjacent after sorting by length;
// UNIQUESORT must still return 0 and leave the array unmodified.
var a = ["aa", "c", "bb"];
trace('// ["aa", "c", "bb"].sort(byLen, Array.UNIQUESORT)');
trace(a.sort(byLen, Array.UNIQUESORT));
trace(a);
trace("");

// No duplicates under byLen, so the array is sorted by length.
var a = ["ccc", "a", "bb"];
trace('// ["ccc", "a", "bb"].sort(byLen, Array.UNIQUESORT)');
trace(a.sort(byLen, Array.UNIQUESORT));
trace(a);
trace("");

fscommand("quit");
