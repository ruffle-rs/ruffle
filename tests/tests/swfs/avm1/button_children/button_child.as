trace("// clip _name:");
trace(_name);

trace("// clip -> parent:");
trace(_parent);

var n = _name;
trace("// clip -> parent -> clip:");
trace(_parent[n]._name);
