// expect: 0
// N13: `T?` of a value type is a real `Nullable<T>`: a value and a
// has-value flag, with HasValue, Value, TryGetValue, GetValueOrDefault,
// `??`, `??=`, `null` assignment and comparison, and lifted operators.
class Program {
	static int? Find(int k) {
		if (k > 0) { return k * 10; }
		return null;
	}
	static int OrZero(int? v) { return v ?? 0; }
	public static int32 Main() {
		int32 bad = 0;
		int? intn = 100;
		int? intn2 = null;
		if (!intn.HasValue || intn2.HasValue) { bad += 1; }
		if (intn.Value != 100) { bad += 2; }
		int i = intn ?? 200;
		if (i != 100) { bad += 4; }
		i = intn2 ?? (int16)200;
		if (i != 200) { bad += 8; }
		i = 300;
		if (!intn.TryGetValue(ref i) || i != 100) { bad += 16; }
		if (intn2.TryGetValue(ref i) || i != 100) { bad += 32; }
		if (intn2.GetValueOrDefault() != 0 || intn2.GetValueOrDefault(7) != 7) { bad += 64; }
		if (intn == null || intn2 != null || !(intn2 == null)) { bad += 128; }
		if (Find(3) != 30 || Find(-1) != null || OrZero(Find(-1)) != 0 || OrZero(4) != 4) { bad += 256; }

		float? fn = 9.0f;
		let fn2 = fn + intn;
		if (fn2 != 109) { bad += 512; }
		let fn3 = fn + intn2;
		if (fn3 != null) { bad += 1024; }

		int? iNull = null;
		bool? bNull = null;
		if (iNull == 0 || iNull <= 0 || iNull >= 0) { bad += 2048; }
		if (bNull == false || bNull == true || !(bNull != true)) { bad += 4096; }
		iNull = 100;
		if (!(iNull >= 50) || iNull < 50 || iNull != 100 || iNull == 99) { bad += 8192; }

		int? iNull2 = 123;
		iNull = null;
		var c = iNull ?? iNull2;
		if (c != 123) { bad += 16384; }
		iNull ??= iNull2;
		if (iNull != 123) { bad += 32768; }
		int k = (int)iNull;
		if (k != 123) { bad += 65536; }
		Result<int32> ir = .Ok(234);
		Result<int32>? irn = ir;
		if (irn case .Ok(let val)) { if (val != 234) { bad += 0x20000; } } else { bad += 0x40000; }
		irn = null;
		if (irn case .Ok(let val2)) { bad += 0x80000; }
		return (bad & 0xFF) | ((bad >> 8) & 0xFF) | (bad >> 16); // non-zero iff bad is
	}
}
