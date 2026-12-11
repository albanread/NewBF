// NewBF corlib — System.Collections.IEnumerator<T> / IEnumerable<T>.
//
// Ported from upstream Beef corlib src/Collections/IEnumerator.bf.
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// Shapes follow upstream, with two documented NewBF divergences (N3):
//   - `GetNext` carries no `mut`: through an interface the receiver is a
//     class or (N23) a struct's box, always a reference, so `mut` would be a
//     no-op.
//   - `IEnumerable<T>.GetEnumerator` returns `IEnumerator<T>` (upstream:
//     `concrete IEnumerator<T>`). NewBF has no `concrete` return; an
//     `IEnumerable<T>`-typed value therefore hands back a HEAP enumerator through
//     the itable, which the consumer owns (`foreach` deletes it on loop exit).
//   - `IResettable` / `IRefEnumerator<T>` / `IRefEnumerable<T>` are not ported
//     yet (no consumer; ref-returning enumerators need `ref` generics).
//
// A List<T> still `foreach`es through its own Count/Get fast path; the interface
// pair is what an `IEnumerable<T>` / `IEnumerator<T>`-typed value dispatches
// through (lower.rs, the interface-typed `foreach` branch).
interface IEnumerator<T>
{
	Result<T> GetNext();
}

interface IEnumerable<T>
{
	IEnumerator<T> GetEnumerator();
}
