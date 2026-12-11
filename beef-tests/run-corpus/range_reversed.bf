// expect: 0
// N14: `foreach` over `(lo..<hi).Reversed` and `(lo...hi).Reversed` counts
// down from the last value of the range.
class Program {
	public static int32 Main() {
		int32 bad = 0;
		int total = 0;
		int first = -1;
		for (int i in (1..<10).Reversed) {
			if (first < 0) { first = i; }
			if (i == 5 && total != 9 + 8 + 7 + 6) { bad += 1; }
			total += i;
		}
		if (total != 45 || first != 9) { bad += 2; }
		total = 0;
		for (int i in (1...10).Reversed) {
			if (i == 5 && total != 10 + 9 + 8 + 7 + 6) { bad += 4; }
			total += i;
		}
		if (total != 55) { bad += 8; }
		int n = 0;
		for (int i in (3..<3).Reversed) { n++; }
		if (n != 0) { bad += 16; }
		return bad;
	}
}
