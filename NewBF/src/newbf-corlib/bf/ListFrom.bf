// N40: a list of what an enumerator gives: `scope List<StringView>(s.Split(','))`.
namespace System.Collections;

extension List<T> {
	public this(IEnumerator<T> enumerator) : this() {
		for (let item in enumerator) { this.Add(item); }
	}
}
