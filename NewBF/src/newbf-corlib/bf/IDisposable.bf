// NewBF corlib — System.IDisposable.
//
// Ported from upstream Beef corlib src/System.bf.
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// `Dispose` carries no `mut`, as `IEnumerator.GetNext` does not (IEnumerator.bf).
interface IDisposable
{
	void Dispose();
}
