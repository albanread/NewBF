// NewBF corlib: System.IEquatable and System.IEquatable<T> (N44), as
// upstream's (BeefLibs corlib, MIT, Copyright (c) 2019 BeefyTech LLC). Of the
// numbers only `float` lists it, as there. Read only by a program that names
// them.
interface IEquatable {
	bool Equals(Object val);
}

interface IEquatable<T> {
	bool Equals(T val2);
}

extension Float : IEquatable<float> {}
