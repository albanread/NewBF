// NewBF corlib: System.Comparison<T> (N46), as upstream's IComparable.bf has it
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC).
delegate int Comparison<T>(T lhs, T rhs);
