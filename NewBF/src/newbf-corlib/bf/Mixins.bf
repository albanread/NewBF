// NewBF corlib — upstream's global container mixins (System.bf's `static`
// block: ClearAndDeleteItems!, DeleteContainerAndItems!, ...).
// Ported from Beef's corlib, Copyright (c) 2019 BeefyTech LLC (MIT).
namespace System
{
	static
	{
		public static mixin DeleteContainerAndItems(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value;
				delete container;
			}
		}

		public static mixin ClearAndDeleteItems(var container)
		{
			for (var value in container)
				delete value;
			container.Clear();
		}

		// N47: and as a method.
		public static void ClearAndDeleteItems<T>(List<T> container) where T : var
		{
			for (var value in container)
				delete value;
			container.Clear();
		}

		public static mixin DeleteAndClearItems(var container)
		{
			for (var value in container)
				delete value;
			container.Clear();
		}

		public static mixin DeleteDictionaryAndKeys(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value.key;
				delete container;
			}
		}

		public static mixin DeleteDictionaryAndValues(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value.value;
				delete container;
			}
		}

		public static mixin DeleteDictionaryAndKeysAndValues(var container)
		{
			if (container != null)
			{
				for (var value in container)
				{
					delete value.key;
					delete value.value;
				}
				delete container;
			}
		}

		public static mixin DeleteContainerAndDisposeItems(var container)
		{
			if (container != null)
			{
				for (var value in container)
					value.Dispose();
				delete container;
			}
		}

		public static mixin ClearAndDisposeItems(var container)
		{
			if (container != null)
			{
				for (var value in container)
					value.Dispose();
				container.Clear();
			}
		}

		// A text of `obj` that lasts as long as the method.
		public static mixin ToStackString(var obj)
		{
			var str = scope:: String();
			obj.ToString(str);
			str
		}

		public static void ThrowUnimplemented()
		{
			Runtime.FatalError("Not implemented");
		}

		public static mixin NOP()
		{
		}

		// The value of a result; an error leaves the method with it.
		public static mixin Try(var result)
		{
			if (result case .Err(var err))
				return .Err((.)err);
			result.Get()
		}

		public static mixin TrySilent(var result)
		{
			if (result case .Err)
				return default;
			result.Get()
		}

		public static mixin Swap(var a, var b)
		{
			let temp = a;
			a = b;
			b = temp;
		}

		public static mixin DeleteAndNullify(var val)
		{
			delete val;
			val = null;
		}

		// N42: `new:ScopedAlloc! T()`: room for a small object in the scope's
		// own memory and for a large one on the heap, both given back when the
		// scope ends, and the object's destructor called first.
		public static mixin ScopedAlloc<T>(int size, int align)
		{
			void* data;
			if (size <= 128)
			{
				data = scope:mixin [Align(16)] uint8[size]* ( ? );
				if (typeof(T).IsObject)
					defer:mixin delete:null Internal.UnsafeCastToObject(data);
			}
			else
			{
				data = new [Align(16)] uint8[size]* ( ? );
				defer:mixin delete data;
				if (typeof(T).IsObject)
					defer:mixin delete:null Internal.UnsafeCastToObject(data);
			}
			data
		}

		public static mixin ScopedAllocZero(int size, int align)
		{
			void* data;
			if (size <= 128)
			{
				data = scope:mixin [Align(16)] uint8[size]*;
			}
			else
			{
				data = new [Align(16)] uint8[size]*;
				defer:mixin delete data;
			}
			data
		}
	}
}
