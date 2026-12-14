// NewBF corlib: `T.Parse(s)` where `T : IParseable<T>` (N43): what upstream's
// primitives give for that interface, a `Result<T>` that keeps no reason.
static class ParseAs<T> {
	public static Result<T> Parse(StringView s) {
		if (T.Parse(s) case .Ok(let v)) { return .Ok(v); }
		return .Err;
	}
}
