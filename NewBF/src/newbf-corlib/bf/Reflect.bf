// NewBF corlib — run-time reflection: the fields and the methods of a type,
// and their use on an object. The file is left out of a program that names
// none of this; with it, the compiler gives the fields and methods of every
// type the program writes in a `typeof` or marks `[Reflect]`.
//
// `mQuery` of a Type, a FieldInfo or a MethodInfo is a function the compiler
// makes: its first argument says what is asked (see `ReflectCalls`).
using System.Collections;

namespace System
{
	static class ReflectCalls
	{
		public const int32 cInvoke = 0;
		public const int32 cOwner = 1;
		public const int32 cType = 2;
		public const int32 cStatic = 3;
		public const int32 cCallable = 4;
		public const int32 cCreate = 5;
		public const int32 cName = 6;
		public const int32 cPublic = 7;
		public const int32 cParam = 16;
		public const int32 cInterface = 4096;

		// Whether a member of `type` is one that `flags` asks for (N43).
		public static bool Wanted(void* query, Type type, System.Reflection.BindingFlags flags)
		{
			int32 f = (int32)flags;
			if ((f & 2) != 0 && AskType(query, cOwner) != type) return false;
			if ((f & 12) != 0 && (f & (Ask(query, cStatic) != null ? 8 : 4)) == 0) return false;
			return (f & 48) == 0 || (f & (Ask(query, cPublic) != null ? 16 : 32)) != 0;
		}

		public static void* Ask(void* query, int32 what)
		{
			if (query == null) return null;
			let ask = (function void*(int32, void*, void*, void*))query;
			return ask(what, null, null, null);
		}

		public static Type AskType(void* query, int32 what)
		{
			void* p = Ask(query, what);
			if (p == null) return null;
			return *(Type*)p;
		}

		// Where the value of a boxed struct, or the fields of an object, are.
		public static void* Data(Object obj)
		{
			uint8* p = (uint8*)Internal.UnsafeCastToPtr(obj);
			return obj.GetType().IsObject ? p : p + sizeof(void*);
		}

		// Whether a `to` can be a `from`.
		public static bool Takes(Type to, Type from)
		{
			if (to == typeof(Object)) return true;
			Type t = from;
			while (t != null)
			{
				if (t == to) return true;
				t = t.BaseType;
			}
			return false;
		}
	}

	// A value with its type.
	struct Variant
	{
		public Type mType;
		// The value, or its address when it is larger than this.
		int[2] mData;
		// Puts the value at an address in an object (N43).
		function Object(void*) mBox;

		public Type VariantType { get { return mType; } }
		public bool HasValue { get { return mType != null; } }
		public bool IsObject { get { return mType != null && mType.IsObject; } }

		static int SizeOf(Type type) { return type.IsObject ? sizeof(void*) : type.Size; }

		// Where the value is.
		public void* DataPtr
		{
			get
			{
				if (mType != null && SizeOf(mType) > sizeof(int) * 2) return (void*)mData[0];
				return &mData;
			}
		}

		// The `type` at `data`, copied.
		public static Variant CreateFromPtr(Type type, void* data)
		{
			Variant v = .();
			v.mType = type;
			int size = SizeOf(type);
			if (size > sizeof(int) * 2) v.mData[0] = (int)Internal.StdMalloc(size);
			Internal.MemCpy(v.DataPtr, data, size);
			return v;
		}

		public static Variant Create<T>(T val)
		{
			T copy = val;
			Variant v = CreateFromPtr(typeof(T), &copy);
			v.mBox = => Box<T>;
			return v;
		}

		static Object Box<T>(void* p) => new box *(T*)p;

		// The value in an object of its own, which its user deletes; `.Err`
		// where it is an object already.
		public Result<Object> GetBoxed()
		{
			if (mType == null || IsObject) return .Err;
			if (mBox != null) return .Ok(mBox(DataPtr));
			if (mType == typeof(int)) return .Ok(Box<int>(DataPtr));
			if (mType == typeof(int32)) return .Ok(Box<int32>(DataPtr));
			if (mType == typeof(double)) return .Ok(Box<double>(DataPtr));
			if (mType == typeof(float)) return .Ok(Box<float>(DataPtr));
			if (mType == typeof(bool)) return .Ok(Box<bool>(DataPtr));
			return .Err;
		}

		public T Get<T>()
		{
			Type want = typeof(T);
			if (mType == null || !(want == mType || want.IsObject && mType.IsObject))
			{
				String msg = scope String();
				msg.Append("Variant.Get: the value is ");
				msg.Append(mType == null ? "nothing" : mType.GetName());
				msg.Append(", not ");
				msg.Append(want.GetName());
				Runtime.FatalError(msg);
			}
			return *(T*)DataPtr;
		}

		public void Dispose() mut
		{
			if (mType != null && SizeOf(mType) > sizeof(int) * 2) Internal.StdFree((void*)mData[0]);
			mType = null;
		}
	}

	extension Type
	{
		public Type BaseType { get { return ReflectCalls.AskType(mQuery, ReflectCalls.cOwner); } }
		public Span<FieldInfo> GetFields() { return Span<FieldInfo>(mFields, mFieldCount); }
		public Span<MethodInfo> GetMethods() { return Span<MethodInfo>(mMethods, mMethodCount); }
		// Those of them that the flags ask for, with those of its base classes
		// unless `.DeclaredOnly` is among the flags.
		public FieldsWanted GetFields(System.Reflection.BindingFlags bindingFlags)
		{
			FieldsWanted e = .();
			e.mType = this;
			e.mFlags = bindingFlags;
			return e;
		}
		public MethodsWanted GetMethods(System.Reflection.BindingFlags bindingFlags)
		{
			MethodsWanted e = .();
			e.mType = this;
			e.mFlags = bindingFlags;
			return e;
		}

		public Result<FieldInfo> GetField(StringView name)
		{
			for (int32 i < mFieldCount) if (mFields[i].Name == name) return .Ok(mFields[i]);
			return .Err;
		}

		// The first of that name.
		public Result<MethodInfo> GetMethod(StringView name)
		{
			for (int32 i < mMethodCount) if (mMethods[i].Name == name) return .Ok(mMethods[i]);
			return .Err;
		}

		// Whether this is `type`, or derived from it.
		public bool IsSubtypeOf(Type type)
		{
			Type t = this;
			while (t != null)
			{
				if (t == type) return true;
				t = t.BaseType;
			}
			return false;
		}

		public bool ImplementsInterface(Type checkInterface)
		{
			for (int32 i = 0; true; i++)
			{
				Type t = ReflectCalls.AskType(mQuery, ReflectCalls.cInterface + i);
				if (t == null) return false;
				if (t == checkInterface) return true;
			}
		}

		// An object of this class, made by its constructor without arguments;
		// `.Err` where there is none. Who asks for it deletes it.
		public Result<Object> CreateObject()
		{
			void* p = ReflectCalls.Ask(mQuery, ReflectCalls.cCreate);
			if (p == null) return .Err;
			return .Ok(Internal.UnsafeCastToObject(p));
		}

		// The same in room that `alloc` gives: `delete:alloc` takes it back.
		public Result<Object> CreateObject(IRawAllocator alloc)
		{
			if (!IsObject || mQuery == null) return .Err;
			void* room = alloc.Alloc(mSize, 16);
			Internal.MemSet(room, 0, mSize);
			let ask = (function void*(int32, void*, void*, void*))mQuery;
			void* p = ask(ReflectCalls.cCreate, room, null, null);
			if (p == null)
			{
				alloc.Free(room);
				return .Err;
			}
			return .Ok(Internal.UnsafeCastToObject(p));
		}

		public void GetFullName(String strBuffer)
		{
			void* p = ReflectCalls.Ask(mQuery, ReflectCalls.cName);
			strBuffer.Append(p == null ? mName : (char8*)p);
		}

		public bool IsGenericType { get { return GetGenericArg(0) != null; } }
		public int32 GenericParamCount
		{
			get
			{
				int32 n = 0;
				while (GetGenericArg(n) != null) n++;
				return n;
			}
		}
		// The type argument `i` of an instance of a generic type, or null.
		public Type GetGenericArg(int i)
		{
			if (i < 0) return null;
			return ReflectCalls.AskType(mQuery, ReflectCalls.cParam + (int32)i);
		}
	}

	struct FieldsWanted : IEnumerator<FieldInfo>
	{
		public Type mType;
		public System.Reflection.BindingFlags mFlags;
		int32 mIndex = -1;
		public this() { mType = null; mFlags = .Default; }
		public int32 Index { get { return mIndex; } }
		public Result<FieldInfo> GetNext() mut
		{
			Span<FieldInfo> all = mType.GetFields();
			while (++mIndex < all.Length)
			{
				FieldInfo f = all[mIndex];
				if (ReflectCalls.Wanted(f.mQuery, mType, mFlags)) return .Ok(f);
			}
			return .Err;
		}
	}

	struct MethodsWanted : IEnumerator<MethodInfo>
	{
		public Type mType;
		public System.Reflection.BindingFlags mFlags;
		int32 mIndex = -1;
		public this() { mType = null; mFlags = .Default; }
		public int32 Index { get { return mIndex; } }
		public Result<MethodInfo> GetNext() mut
		{
			Span<MethodInfo> all = mType.GetMethods();
			while (++mIndex < all.Length)
			{
				MethodInfo m = all[mIndex];
				if (ReflectCalls.Wanted(m.mQuery, mType, mFlags)) return .Ok(m);
			}
			return .Err;
		}
	}

	extension FieldInfo
	{
		public bool IsPublic { get { return ReflectCalls.Ask(mQuery, ReflectCalls.cPublic) != null; } }
		public StringView Name { get { return StringView(mName); } }
		public Type FieldType { get { return ReflectCalls.AskType(mQuery, ReflectCalls.cType); } }
		public Type DeclaringType { get { return ReflectCalls.AskType(mQuery, ReflectCalls.cOwner); } }

		public bool IsStatic { get { return ReflectCalls.Ask(mQuery, ReflectCalls.cStatic) != null; } }
		public bool IsInstanceField { get { return !IsStatic; } }

		// Where the field of `target` is; null when it has no such field.
		void* Place(Object target)
		{
			void* place = ReflectCalls.Ask(mQuery, ReflectCalls.cStatic);
			if (place != null) return place;
			if (target == null || !ReflectCalls.Takes(DeclaringType, target.GetType())) return null;
			return (uint8*)ReflectCalls.Data(target) + mOffset;
		}

		public Result<Variant> GetValue(Object target)
		{
			void* p = Place(target);
			Type type = FieldType;
			if (p == null || type == null) return .Err;
			return .Ok(Variant.CreateFromPtr(type, p));
		}

		public Result<void> GetValue<T>(Object target, out T val)
		{
			val = default;
			void* p = Place(target);
			Type type = FieldType;
			if (p == null || type == null || !ReflectCalls.Takes(typeof(T), type)) return .Err;
			val = *(T*)p;
			return .Ok;
		}

		public Result<T> GetValue<T>(Object target)
		{
			T val;
			if (this.GetValue<T>(target, out val) case .Err) return .Err;
			return .Ok(val);
		}

		public Result<void> SetValue(Object target, Object value)
		{
			void* p = Place(target);
			Type type = FieldType;
			if (p == null || type == null) return .Err;
			if (value == null)
			{
				if (!type.IsObject) return .Err;
				*(void**)p = null;
				return .Ok;
			}
			if (!ReflectCalls.Takes(type, value.GetType())) return .Err;
			if (type.IsObject) *(void**)p = Internal.UnsafeCastToPtr(value);
			else Internal.MemCpy(p, ReflectCalls.Data(value), type.Size);
			return .Ok;
		}
	}

	extension MethodInfo
	{
		public bool IsPublic { get { return ReflectCalls.Ask(mQuery, ReflectCalls.cPublic) != null; } }
		public StringView Name { get { return StringView(mName); } }
		// (N44: no list here holds either.)
		public bool IsConstructor { get { return Name == "this"; } }
		public bool IsDestructor { get { return Name == "~this"; } }
		public int ParamCount { get { return mParamCount; } }
		public Type ReturnType { get { return ReflectCalls.AskType(mQuery, ReflectCalls.cType); } }
		public Type DeclaringType { get { return ReflectCalls.AskType(mQuery, ReflectCalls.cOwner); } }
		public bool IsStatic { get { return ReflectCalls.Ask(mQuery, ReflectCalls.cStatic) != null; } }
		// Null for a type that has no Type: a pointer, an array, a delegate.
		public Type GetParamType(int i)
		{
			if (i < 0 || i >= mParamCount) return null;
			return ReflectCalls.AskType(mQuery, ReflectCalls.cParam + (int32)i);
		}

		public enum CallError
		{
			case None;
			case InvalidTarget;
			case InvalidArgument(int32 index);
			case ParamCount;
			case NotCallable;
		}

		// Calls the method: `target` is the object (a boxed struct for a struct's
		// method) or null for a static one. Each argument must be of its
		// parameter's type; that of a `ref` is a box, whose value is changed.
		public Result<Variant, CallError> Invoke(Object target, params Object[] args)
		{
			if (ReflectCalls.Ask(mQuery, ReflectCalls.cCallable) == null) return .Err(.NotCallable);
			if (args.Count != mParamCount || mParamCount > 16) return .Err(.ParamCount);
			void* self = null;
			if (!IsStatic)
			{
				if (target == null || !ReflectCalls.Takes(DeclaringType, target.GetType())) return .Err(.InvalidTarget);
				self = ReflectCalls.Data(target);
			}
			void*[16] places = default;
			void*[16] refs = default;
			for (int32 i < mParamCount)
			{
				Type type = GetParamType(i);
				Object arg = args[i];
				if (type == null || (arg == null ? !type.IsObject : !ReflectCalls.Takes(type, arg.GetType()))) return .Err(.InvalidArgument(i));
				if (type.IsObject)
				{
					refs[i] = Internal.UnsafeCastToPtr(arg);
					places[i] = &refs[i];
				}
				else places[i] = ReflectCalls.Data(arg);
			}
			Type type = ReturnType;
			int size = type == null ? 0 : (type.IsObject ? sizeof(void*) : type.Size);
			int[16] small = default;
			void* ret = size > sizeof(int) * 16 ? Internal.StdMalloc(size) : &small;
			let call = (function void*(int32, void*, void*, void*))mQuery;
			call(ReflectCalls.cInvoke, self, &places, ret);
			Variant result = .();
			if (type != null) result = Variant.CreateFromPtr(type, ret);
			if (size > sizeof(int) * 16) Internal.StdFree(ret);
			return .Ok(result);
		}
	}
}
