// NewBF corlib — System.Globalization.CultureInfo (N46), after upstream's
// CultureInfo.bf (Copyright (c) 2019 BeefyTech LLC, MIT). The invariant one
// only: it is the current one too, whatever the system is set to, and a name
// gives it under that name. Left out of a program that names none.
class CultureInfo : IFormatProvider {
	static CultureInfo sInvariant = new CultureInfo("") ~ delete _;

	String mName = new String() ~ delete _;

	public this(String name) { this.mName.Append(name); }
	public StringView Name { get { return this.mName; } }
	public static CultureInfo InvariantCulture { get { return CultureInfo.sInvariant; } }
	public static CultureInfo CurrentCulture { get { return CultureInfo.sInvariant; } }
	public static CultureInfo CurrentUICulture { get { return CultureInfo.sInvariant; } }
	public Object GetFormat(Type formatType) { return null; }
}
