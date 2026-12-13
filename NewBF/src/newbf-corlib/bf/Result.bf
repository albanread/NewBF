// NewBF corlib — System.Result<T, E> / Result<T>: a generic tagged-union, either
// an `Ok(payload)` or an `Err(error)` (MX-T5, mixins.md §3.7). Monomorphized per
// `(T, E)` into a value struct `{$disc:i32, $p0:T, $p1:E}` — the same machinery as
// `Option<T>` and any layoutable payload enum, with the type params resolved
// through the instantiation's env (`enum_is_layoutable` gate, proven by MX-T4.5).
//
// It is the canonical Result the corpus shares: a corpus program that USES
// `Result<int32,bool>` (constructs `.Ok`/`.Err`, `switch`es, `Unwrap()`/`Value`)
// no longer needs to declare its own — exactly like `Option<int32>` rides the
// prelude `Option<T>`. Because monomorph keys are by SIMPLE NAME
// (`mangle_generic` → `Result$i32$bool`, namespace-agnostic) and the generic-decl
// index is FIRST-WINS (`index_generic_decls`), this prelude `Result` is the one
// definition the whole corpus resolves to.
//
// Construct it qualified — `Result<int32,bool>.Ok(5)` / `.Err(false)` — or target-
// typed (`.Ok(x)`/`.Err(x)` against the declared/return type), and read the payload
// with `switch` / `case .Ok(let v)`, or via `Unwrap()` / the `Value` property.
enum Result<T, E>
{
	case Ok(T value);
	case Err(E error);

	// N26: upstream's conversions, as on `Result<T>`.
	public static implicit operator Result<T, E>(T value)
	{
		return .Ok(value);
	}

	public static implicit operator T(Result<T, E> result)
	{
		return result.Unwrap();
	}

	// The `Ok` payload. N38: an `Err` stops the program, as upstream's (it gave
	// the zeroed `T`).
	public T Unwrap()
	{
		switch (this)
		{
		case .Ok(var v): return v;
		case .Err(var e): Runtime.FatalError("Unhandled error in result"); return default;
		}
	}

	// N41: of a call whose value nobody takes (the checks write it there).
	public void ReturnValueDiscarded()
	{
		if (this case .Err(var e))
		{
			String s = scope .("Unhandled error in result:\n ");
			s.AppendF("{}", e);
			Runtime.FatalError(s);
		}
	}

	// N38: upstream's other ways at the value.
	public void IgnoreError() { }
	public T Get() { return Unwrap(); }
	public T Get(T defaultVal)
	{
		if (this case .Ok(var v)) { return v; }
		return defaultVal;
	}
	public T GetValueOrDefault()
	{
		if (this case .Ok(var v)) { return v; }
		return default;
	}

	public T Value
	{
		get
		{
			switch (this)
			{
			case .Ok(var v): return v;
			case .Err(var e): Runtime.FatalError("Unhandled error in result"); return default;
			}
		}
	}
}

// Single-type-param convenience: `Result<T>` is `Ok(T)` or a payloadless `Err`
// (the error type defaulted away). Its `Value`/`Unwrap` mirror the two-param form.
enum Result<T>
{
	case Ok(T value);
	case Err;

	// N25: upstream's conversions (`return value;` in a `Result<T>` method;
	// `T v = result;`).
	public static implicit operator Result<T>(T value)
	{
		return .Ok(value);
	}

	public static implicit operator T(Result<T> result)
	{
		return result.Unwrap();
	}

	// N41: of a call whose value nobody takes (the checks write it there).
	public void ReturnValueDiscarded()
	{
		if (this case .Err) { Runtime.FatalError("Unhandled error in result"); }
	}

	// N38: upstream's other ways at the value.
	public void IgnoreError() { }
	public T Get() { return Unwrap(); }
	public T Get(T defaultVal)
	{
		if (this case .Ok(var v)) { return v; }
		return defaultVal;
	}
	public T GetValueOrDefault()
	{
		if (this case .Ok(var v)) { return v; }
		return default;
	}

	public T Unwrap()
	{
		switch (this)
		{
		case .Ok(var v): return v;
		case .Err: Runtime.FatalError("Unhandled error in result"); return default;
		}
	}

	public T Value
	{
		get
		{
			switch (this)
			{
			case .Ok(var v): return v;
			case .Err: Runtime.FatalError("Unhandled error in result"); return default;
			}
		}
	}
}
