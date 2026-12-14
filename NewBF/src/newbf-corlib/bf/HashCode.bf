// NewBF corlib: System.HashCode (N43), by upstream Beef's names and its Mix
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC). Upstream's Generate reads
// the fields of any type; this one asks the value's own `GetHashCode`.
static class HashCode {
	public static int Generate<T>(T value) where T : IHashable { return value.GetHashCode(); }
	public static int Mix(int hash, int hash2) { return ((hash ^ hash2) << 5) &- hash; }
}
