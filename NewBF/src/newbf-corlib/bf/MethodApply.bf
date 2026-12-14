// NewBF corlib — compile-time support for IComptimeMethodApply (N30).

// N30: what an `ApplyToMethod` body sees as its method at compile time: the
// method's display name (`Ns.Type.Name(int a, int b)`), its parameter names
// and count, its return type, and the entry and exit code emitted so far.
class __NewBFMethodApply {
	public String mDisplay = new .() ~ delete _;
	public List<String> mNames = new .() ~ DeleteContainerAndItems!(_);
	public int32 mCount;
	public Type mReturnType;
	public String mEntry = new .() ~ delete _;
	public String mExit = new .() ~ delete _;

	public this(char8* display, char8* names, int32 count, Type returnType) {
		mDisplay.Append(display);
		mCount = count;
		mReturnType = returnType;
		String cur = new .();
		int i = 0;
		while (names[i] != 0) {
			if (names[i] == ',') { mNames.Add(cur); cur = new .(); } else { cur.Append(names[i]); }
			i++;
		}
		if (count > 0) { mNames.Add(cur); } else { delete cur; }
	}
	public int ParamCount { get { return mCount; } }
	public String GetParamName(int i) { return mNames[i]; }
	public Type ReturnType { get { return mReturnType; } }
	public void ToString(String s) { s.Append(mDisplay); }

	public static void Entry(__NewBFMethodApply m, String text) { m.mEntry.Append(text); m.mEntry.Append("; "); }
	public static void Exit(__NewBFMethodApply m, String text) { m.mExit.Append(text); m.mExit.Append("; "); }
}

// N30: what an `IOnFieldInit.OnFieldInit` body sees as its field at compile
// time: the field's name and the type that declares it.
class __NewBFFieldApply {
	public String mName = new .() ~ delete _;
	public Type mDeclaringType;
	public Type mFieldType;

	public this(char8* name, Type declaringType, Type fieldType) {
		mFieldType = fieldType;
		mName.Append(name);
		mDeclaringType = declaringType;
	}
	public String Name { get { return mName; } }
	public Type DeclaringType { get { return mDeclaringType; } }
	public Type FieldType { get { return mFieldType; } }
	public void ToString(String s) { s.Append(mName); }
}
