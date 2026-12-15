#!/usr/bin/env python3
"""Generate the Cortex package catalog from reviewed category templates.

Each package gets the category template plus optional package-specific extras.
Function names are prefixed with the package name so any combination of imports
stays collision-free. The ai_* packages are hand-written and are catalogued but
never overwritten by this generator.
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ROOT / "packages"
CATALOG = PACKAGES / "catalog.tsv"
VERSION = "0.1.0"
HAND_WRITTEN = {"ai_vector", "ai_linear", "ai_knn", "ai_metrics", "ai_nlp"}
PACKAGE_VERSIONS = {package: "0.2.0" for package in HAND_WRITTEN}
PACKAGE_VERSIONS.update({
    "stats_correlation": "0.2.0",
    "stats_moving": "0.2.0",
    "stats_outlier": "0.2.0",
    "matrix_stats": "0.2.0",
    "matrix_transform": "0.2.0",
    "probability_basic": "0.2.0",
    "probability_dist": "0.2.0",
    "probability_odds": "0.2.0",
    "probability_sampling": "0.2.0",
})

CATEGORIES = {}

CATEGORIES["text"] = {
    "ar": "أدوات نصية",
    "en": "Text helpers",
    "packages": [
        ("text_basic", "أساسيات النصوص", "Basic text"),
        ("text_unicode", "نصوص يونيكود", "Unicode text"),
        ("text_arabic", "معالجة النصوص العربية", "Arabic text"),
        ("text_english", "معالجة النصوص الإنجليزية", "English text"),
        ("text_slug", "توليد المعرفات النصية", "Slugs and identifiers"),
    ],
    "functions": [
        ("upper", "s", 'return upper(s)'),
        ("lower", "s", 'return lower(s)'),
        ("trim", "s", 'return trim(s)'),
        ("starts_with", "s p", 'return starts_with(s, p)'),
        ("ends_with", "s p", 'return ends_with(s, p)'),
        ("split_words", "s", 'return words(s)'),
        ("join_words", "xs", 'return join(xs, " ")'),
        ("repeat", "s n", 'return repeat_text(s, n)'),
        ("reverse", "s", 'return reverse_text(s)'),
        ("count", "s sub", 'return count_text(s, sub)'),
    ],
}

CATEGORIES["list"] = {
    "ar": "أدوات القوائم",
    "en": "List helpers",
    "packages": [
        ("list_basic", "أساسيات القوائم", "Basic lists"),
        ("list_stack", "عمليات المكدس", "Stack operations"),
        ("list_queue", "عمليات الطابور", "Queue operations"),
        ("list_set", "عمليات المجموعات", "Set operations"),
        ("list_range", "توليد النطاقات", "Ranges and chunks"),
    ],
    "functions": [
        ("push", "xs v", 'return push(xs, v)'),
        ("pop", "xs", 'return pop(xs)'),
        ("first", "xs", 'return first(xs)'),
        ("last", "xs", 'return last(xs)'),
        ("slice", "xs a b", 'return slice(xs, a, b)'),
        ("reverse", "xs", 'return reverse(xs)'),
        ("sort", "xs", 'return sort(xs)'),
        ("contains", "xs v", 'return contains(xs, v)'),
        ("index_of", "xs v", 'return index_of(xs, v)'),
        ("unique", "xs", 'return unique(xs)'),
    ],
}

CATEGORIES["math"] = {
    "ar": "أدوات رياضية",
    "en": "Math helpers",
    "packages": [
        ("math_basic", "العمليات الحسابية", "Basic arithmetic"),
        ("math_float", "الأعداد العشرية", "Floating point"),
        ("math_int", "الأعداد الصحيحة", "Integer math"),
        ("math_angle", "الزوايا والمثلثات", "Angles and trigonometry"),
        ("math_units", "التحويل بين الوحدات", "Unit conversion"),
    ],
    "functions": [
        ("add", "a b", 'return a + b'),
        ("sub", "a b", 'return a - b'),
        ("mul", "a b", 'return a * b'),
        ("div", "a b", 'return a / b'),
        ("mod", "a b", 'return a % b'),
        ("abs", "a", 'return abs(a)'),
        ("min", "a b", 'return min(a, b)'),
        ("max", "a b", 'return max(a, b)'),
        ("sqrt", "a", 'return sqrt(a)'),
        ("clamp", "a low high", 'return clamp_num(a, low, high)'),
    ],
}

CATEGORIES["stats"] = {
    "ar": "الإحصاء",
    "en": "Statistics",
    "packages": [
        ("stats_basic", "إحصاءات أساسية", "Basic statistics"),
        ("stats_moving", "المتوسطات المتحركة", "Moving averages"),
        ("stats_describe", "وصف البيانات", "Describe data"),
        ("stats_outlier", "كشف الشواذ", "Outlier detection"),
        ("stats_correlation", "الارتباط", "Correlation"),
    ],
    "functions": [
        ("sum", "xs", 'return sum_list(xs)'),
        ("mean", "xs", 'if len(xs) is 0 {\n  return 0\n}\nreturn sum_list(xs) / len(xs)'),
        ("median", "xs", 'set s to sort(xs)\nset n to len(s)\nif n is 0 {\n  return 0\n}\nif n % 2 is 1 {\n  return s[n // 2]\n}\nreturn (s[n // 2 - 1] + s[n // 2]) / 2'),
        ("variance", "xs", 'set m to {p}_mean(xs)\nset total to 0\nfor each x in xs {\n  set total to total + (x - m) * (x - m)\n}\nif len(xs) is 0 {\n  return 0\n}\nreturn total / len(xs)'),
        ("stddev", "xs", 'return sqrt({p}_variance(xs))'),
        ("minimum", "xs", 'return min_list(xs)'),
        ("maximum", "xs", 'return max_list(xs)'),
        ("range", "xs", 'return {p}_maximum(xs) - {p}_minimum(xs)'),
        ("normalize", "xs", 'set m to {p}_mean(xs)\nset s to {p}_stddev(xs)\nset out to []\nfor each x in xs {\n  if s is 0 {\n    set out to push(out, 0)\n  } else {\n    set out to push(out, (x - m) / s)\n  }\n}\nreturn out'),
        ("zscore", "xs x", 'set s to {p}_stddev(xs)\nif s is 0 {\n  return 0\n}\nreturn (x - {p}_mean(xs)) / s'),
    ],
}

CATEGORIES["algo"] = {
    "ar": "الخوارزميات",
    "en": "Algorithms",
    "packages": [
        ("algo_search", "خوارزميات البحث", "Search algorithms"),
        ("algo_sort", "خوارزميات الترتيب", "Sorting algorithms"),
        ("algo_recursion", "الخوارزميات التكرارية", "Recursive algorithms"),
        ("algo_graph", "خوارزميات الرسوم البيانية", "Graph algorithms"),
        ("algo_string", "خوارزميات النصوص", "String algorithms"),
    ],
    "functions": [
        ("linear_search", "xs target", 'for i from 0 to len(xs) - 1 {\n  if xs[i] is target {\n    return i\n  }\n}\nreturn -1'),
        ("binary_search", "xs target", 'set low to 0\nset high to len(xs) - 1\nwhile low <= high {\n  set mid to (low + high) // 2\n  if xs[mid] is target {\n    return mid\n  }\n  if xs[mid] < target {\n    set low to mid + 1\n  } else {\n    set high to mid - 1\n  }\n}\nreturn -1'),
        ("bubble_sort", "xs", 'set out to slice(xs, 0, len(xs))\nset n to len(out)\nfor i from 0 to n - 1 {\n  for j from 0 to n - 2 - i {\n    if out[j] > out[j + 1] {\n      set t to out[j]\n      set out[j] to out[j + 1]\n      set out[j + 1] to t\n    }\n  }\n}\nreturn out'),
        ("selection_sort", "xs", 'set out to slice(xs, 0, len(xs))\nfor i from 0 to len(out) - 1 {\n  set best to i\n  for j from i + 1 to len(out) - 1 {\n    if out[j] < out[best] {\n      set best to j\n    }\n  }\n  if best is not i {\n    set t to out[i]\n    set out[i] to out[best]\n    set out[best] to t\n  }\n}\nreturn out'),
        ("insertion_sort", "xs", 'set out to slice(xs, 0, len(xs))\nfor i from 1 to len(out) - 1 {\n  set key to out[i]\n  set j to i - 1\n  while j >= 0 and out[j] > key {\n    set out[j + 1] to out[j]\n    set j to j - 1\n  }\n  set out[j + 1] to key\n}\nreturn out'),
        ("quick_sort", "xs", 'if len(xs) <= 1 {\n  return xs\n}\nset pivot to xs[0]\nset left to []\nset right to []\nfor i from 1 to len(xs) - 1 {\n  if xs[i] < pivot {\n    set left to push(left, xs[i])\n  } else {\n    set right to push(right, xs[i])\n  }\n}\nreturn concat(concat({p}_quick_sort(left), [pivot]), {p}_quick_sort(right))'),
        ("merge_sort", "xs", 'if len(xs) <= 1 {\n  return xs\n}\nset mid to len(xs) // 2\nset left to {p}_merge_sort(slice(xs, 0, mid))\nset right to {p}_merge_sort(slice(xs, mid, len(xs)))\nset out to []\nset i to 0\nset j to 0\nwhile i < len(left) and j < len(right) {\n  if left[i] <= right[j] {\n    set out to push(out, left[i])\n    set i to i + 1\n  } else {\n    set out to push(out, right[j])\n    set j to j + 1\n  }\n}\nwhile i < len(left) {\n  set out to push(out, left[i])\n  set i to i + 1\n}\nwhile j < len(right) {\n  set out to push(out, right[j])\n  set j to j + 1\n}\nreturn out'),
        ("factorial", "n", 'return factorial(n)'),
        ("fib", "n", 'return fib(n)'),
        ("gcd", "a b", 'return gcd(a, b)'),
    ],
}

CATEGORIES["data"] = {
    "ar": "معالجة البيانات",
    "en": "Data helpers",
    "packages": [
        ("data_list", "بيانات القوائم", "List data"),
        ("data_dict", "بيانات القواميس", "Dictionary data"),
        ("data_table", "الجداول", "Tables"),
        ("data_jsonl", "أسطر JSON", "JSON lines"),
        ("data_record", "السجلات", "Records"),
    ],
    "functions": [
        ("head", "xs", 'return first(xs)'),
        ("tail", "xs", 'return drop(xs, 1)'),
        ("take_n", "xs n", 'return take(xs, n)'),
        ("drop_n", "xs n", 'return drop(xs, n)'),
        ("chunk_n", "xs n", 'return chunk(xs, n)'),
        ("flatten", "xs", 'return flatten(xs)'),
        ("zip", "xs ys", 'return zip(xs, ys)'),
        ("enumerate", "xs", 'return enumerate(xs)'),
        ("keys", "d", 'return keys(d)'),
        ("values", "d", 'return values(d)'),
    ],
}

CATEGORIES["validate"] = {
    "ar": "التحقق من البيانات",
    "en": "Validation",
    "packages": [
        ("validate_core", "تحقق أساسي", "Core validation"),
        ("validate_text", "تحقق النصوص", "Text validation"),
        ("validate_number", "تحقق الأرقام", "Number validation"),
        ("validate_collection", "تحقق المجموعات", "Collection validation"),
        ("validate_schema", "تحقق المخططات", "Schema validation"),
    ],
    "functions": [
        ("is_empty", "x", 'if type(x) is "str" {\n  return len(x) is 0\n}\nif type(x) is "list" {\n  return len(x) is 0\n}\nif type(x) is "dict" {\n  return len(x) is 0\n}\nreturn x is null'),
        ("is_number", "x", 'set t to type(x)\nreturn t is "int" or t is "float"'),
        ("is_string", "x", 'return type(x) is "str"'),
        ("is_list", "x", 'return type(x) is "list"'),
        ("is_dict", "x", 'return type(x) is "dict"'),
        ("is_bool", "x", 'return type(x) is "bool"'),
        ("between", "x low high", 'return x >= low and x <= high'),
        ("positive", "x", 'return x > 0'),
        ("negative", "x", 'return x < 0'),
        ("non_empty", "x", 'return not {p}_is_empty(x)'),
    ],
}

CATEGORIES["encoding"] = {
    "ar": "الترميز",
    "en": "Encoding",
    "packages": [
        ("encoding_hex", "ترميز سداسي", "Hex encoding"),
        ("encoding_base64", "ترميز Base64", "Base64"),
        ("encoding_url", "ترميز الروابط", "URL encoding"),
        ("encoding_html", "ترميز HTML", "HTML escaping"),
        ("encoding_json", "ترميز JSON", "JSON escaping"),
    ],
    "functions": [
        ("hex_encode", "s", 'return hex_encode(s)'),
        ("hex_decode", "s", 'return hex_decode(s)'),
        ("base64_encode", "s", 'return base64_encode(s)'),
        ("base64_decode", "s", 'return base64_decode(s)'),
        ("url_encode", "s", 'return url_encode(s)'),
        ("url_decode", "s", 'return url_decode(s)'),
        ("html_escape", "s", 'return html_escape(s)'),
        ("html_unescape", "s", 'return html_unescape(s)'),
        ("json_escape", "s", 'return json_escape(s)'),
        ("json_unescape", "s", 'return json_unescape(s)'),
    ],
}

CATEGORIES["time"] = {
    "ar": "الوقت والتاريخ",
    "en": "Time and dates",
    "packages": [
        ("time_basic", "أساسيات الوقت", "Basic time"),
        ("time_duration", "المدد الزمنية", "Durations"),
        ("time_calendar", "التقويم", "Calendar"),
        ("time_clock", "الساعات", "Clock formatting"),
        ("time_schedule", "الجدولة", "Scheduling"),
    ],
    "functions": [
        ("seconds", "n", 'return n'),
        ("minutes", "n", 'return n * 60'),
        ("hours", "n", 'return n * 3600'),
        ("days", "n", 'return n * 86400'),
        ("to_ms", "n", 'return n * 1000'),
        ("to_s", "n", 'return n // 1000'),
        ("clamp_duration", "n low high", 'return clamp_num(n, low, high)'),
        ("is_leap", "y", 'return (y % 4 is 0 and y % 100 is not 0) or y % 400 is 0'),
        ("days_in_month", "y m", 'if m is 2 {\n  if {p}_is_leap(y) {\n    return 29\n  }\n  return 28\n}\nif m is 4 or m is 6 or m is 9 or m is 11 {\n  return 30\n}\nreturn 31'),
        ("format_clock", "total", 'set h to total // 3600\nset m to (total % 3600) // 60\nset s to total % 60\nreturn pad_left(str(h), 2, "0") + ":" + pad_left(str(m), 2, "0") + ":" + pad_left(str(s), 2, "0")'),
    ],
}

CATEGORIES["web"] = {
    "ar": "الويب",
    "en": "Web helpers",
    "packages": [
        ("web_url", "عناوين URL", "URLs"),
        ("web_http", "حالات HTTP", "HTTP status"),
        ("web_headers", "رؤوس HTTP", "Headers"),
        ("web_cookie", "الكوكيز", "Cookies"),
        ("web_router", "التوجيه", "Routing"),
    ],
    "functions": [
        ("url_join", "base path", 'if ends_with(base, "/") {\n  return base + path\n}\nreturn base + "/" + path'),
        ("url_params", "base pairs", 'set out to base\nset first to true\nfor each pair in pairs {\n  if first {\n    set out to out + "?" + pair[0] + "=" + pair[1]\n    set first to false\n  } else {\n    set out to out + "&" + pair[0] + "=" + pair[1]\n  }\n}\nreturn out'),
        ("query_get", "query key", 'set parts to split(query, "&")\nfor each part in parts {\n  set pair to split(part, "=")\n  if len(pair) is 2 and pair[0] is key {\n    return pair[1]\n  }\n}\nreturn null'),
        ("status_ok", "code", 'return code >= 200 and code < 300'),
        ("status_error", "code", 'return code >= 400'),
        ("method_get", "verb", 'return upper(verb) is "GET"'),
        ("method_post", "verb", 'return upper(verb) is "POST"'),
        ("header_get", "headers name", 'return get(headers, lower(name), null)'),
        ("header_set", "headers name value", 'set headers[lower(name)] to value\nreturn headers'),
        ("cookie_parse", "text", 'set out to json_parse("{}")\nset parts to split(text, ";")\nfor each part in parts {\n  set pair to split(trim(part), "=")\n  if len(pair) is 2 {\n    set out[pair[0]] to pair[1]\n  }\n}\nreturn out'),
    ],
}

CATEGORIES["ai"] = {
    "ar": "الذكاء الاصطناعي",
    "en": "AI and machine learning",
    "packages": [
        ("ai_vector", "عمليات المتجهات والمسافات", "Vector operations and distances"),
        ("ai_linear", "انحدار خطي بسيط", "Simple linear regression"),
        ("ai_knn", "تصنيف بأقرب الجيران", "k-NN classification"),
        ("ai_metrics", "مقاييس التصنيف والانحدار", "Classification and regression metrics"),
        ("ai_nlp", "معالجة نصوص وتمثيل كلمات", "Text processing and bag-of-words"),
    ],
    "functions": [
        ("dot", "a b", 'set total to 0\nfor i from 0 to len(a) - 1 {\n  set total to total + a[i] * b[i]\n}\nreturn total'),
        ("norm", "v", 'return sqrt({p}_dot(v, v))'),
        ("normalize_vector", "v", 'set n to {p}_norm(v)\nset out to []\nfor each x in v {\n  if n is 0 {\n    set out to push(out, 0)\n  } else {\n    set out to push(out, x / n)\n  }\n}\nreturn out'),
        ("euclidean", "a b", 'set total to 0\nfor i from 0 to len(a) - 1 {\n  set total to total + (a[i] - b[i]) * (a[i] - b[i])\n}\nreturn sqrt(total)'),
        ("manhattan", "a b", 'set total to 0\nfor i from 0 to len(a) - 1 {\n  set total to total + abs(a[i] - b[i])\n}\nreturn total'),
        ("cosine", "a b", 'set na to {p}_norm(a)\nset nb to {p}_norm(b)\nif na is 0 or nb is 0 {\n  return 0\n}\nreturn {p}_dot(a, b) / (na * nb)'),
        ("softmax", "xs", 'set m to max_list(xs)\nset exps to []\nfor each x in xs {\n  set exps to push(exps, exp(x - m))\n}\nset total to sum_list(exps)\nset out to []\nfor each e in exps {\n  set out to push(out, e / total)\n}\nreturn out'),
        ("argmax", "xs", 'set best to 0\nfor i from 1 to len(xs) - 1 {\n  if xs[i] > xs[best] {\n    set best to i\n  }\n}\nreturn best'),
        ("accuracy", "predicted actual", 'set correct to 0\nfor i from 0 to len(actual) - 1 {\n  if predicted[i] is actual[i] {\n    set correct to correct + 1\n  }\n}\nif len(actual) is 0 {\n  return 0\n}\nreturn correct / len(actual)'),
        ("mse", "predicted actual", 'set total to 0\nfor i from 0 to len(actual) - 1 {\n  set total to total + (predicted[i] - actual[i]) * (predicted[i] - actual[i])\n}\nif len(actual) is 0 {\n  return 0\n}\nreturn total / len(actual)'),
    ],
}

CATEGORIES["robot"] = {
    "ar": "الروبوتات",
    "en": "Robotics",
    "packages": [
        ("robot_kinematics", "حركية الروبوت", "Kinematics"),
        ("robot_motor", "المحركات", "Motors"),
        ("robot_pid", "التحكم PID", "PID control"),
        ("robot_sensor", "الحساسات", "Sensors"),
        ("robot_control", "التحكم العام", "Control helpers"),
    ],
    "functions": [
        ("clamp_speed", "speed max_speed", 'return clamp_num(speed, 0 - max_speed, max_speed)'),
        ("wheel_turns", "distance radius", 'return distance / (2 * pi() * radius)'),
        ("ticks_to_distance", "ticks per_rev radius", 'return ticks / per_rev * 2 * pi() * radius'),
        ("distance_to_ticks", "distance per_rev radius", 'return distance / (2 * pi() * radius) * per_rev'),
        ("pid", "error previous integral kp ki kd", 'return kp * error + ki * integral + kd * (error - previous)'),
        ("angle_wrap", "angle", 'while angle > 180 {\n  set angle to angle - 360\n}\nwhile angle < 0 - 180 {\n  set angle to angle + 360\n}\nreturn angle'),
        ("deg_to_rad", "d", 'return rad(d)'),
        ("rad_to_deg", "r", 'return deg(r)'),
        ("sensor_map", "value in_min in_max out_min out_max", 'if in_max is in_min {\n  return out_min\n}\nreturn out_min + (value - in_min) * (out_max - out_min) / (in_max - in_min)'),
        ("smooth", "previous current alpha", 'return alpha * current + (1 - alpha) * previous'),
    ],
}

CATEGORIES["game"] = {
    "ar": "الألعاب",
    "en": "Games",
    "packages": [
        ("game_grid", "الشبكات", "Grids"),
        ("game_dice", "النرد", "Dice"),
        ("game_cards", "البطاقات", "Cards"),
        ("game_score", "النقاط", "Scoring"),
        ("game_maze", "المتاهات", "Mazes"),
    ],
    "functions": [
        ("grid_new", "rows cols value", 'set out to []\nfor r from 1 to rows {\n  set row to []\n  for c from 1 to cols {\n    set row to push(row, value)\n  }\n  set out to push(out, row)\n}\nreturn out'),
        ("grid_get", "grid row col", 'return grid[row][col]'),
        ("grid_set", "grid row col value", 'set grid[row][col] to value\nreturn grid'),
        ("grid_in_bounds", "grid row col", 'return row >= 0 and row < len(grid) and col >= 0 and col < len(grid[0])'),
        ("grid_neighbors", "grid row col", 'set out to []\nfor dr from -1 to 1 {\n  for dc from -1 to 1 {\n    if not (dr is 0 and dc is 0) {\n      set r to row + dr\n      set c to col + dc\n      if {p}_grid_in_bounds(grid, r, c) {\n        set out to push(out, [r, c])\n      }\n    }\n  }\n}\nreturn out'),
        ("manhattan", "a b", 'return abs(a[0] - b[0]) + abs(a[1] - b[1])'),
        ("dice", "sides", 'return random_int(1, sides)'),
        ("shuffle", "xs", 'set out to slice(xs, 0, len(xs))\nif len(out) > 1 {\n  for i from len(out) - 1 to 1 {\n    set j to random_int(0, i)\n    set t to out[i]\n    set out[i] to out[j]\n    set out[j] to t\n  }\n}\nreturn out'),
        ("score", "hits", 'return hits * 10'),
        ("winner", "scores", 'return index_of(scores, max_list(scores))'),
    ],
}

CATEGORIES["finance"] = {
    "ar": "المالية",
    "en": "Finance",
    "packages": [
        ("finance_basic", "حسابات مالية", "Basic finance"),
        ("finance_interest", "الفائدة", "Interest"),
        ("finance_loan", "القروض", "Loans"),
        ("finance_profit", "الربح", "Profit"),
        ("finance_tax", "الضرائب", "Taxes"),
    ],
    "functions": [
        ("percent", "part whole", 'if whole is 0 {\n  return 0\n}\nreturn part / whole * 100'),
        ("percent_of", "whole p", 'return whole * p / 100'),
        ("compound", "principal rate years", 'return principal * (1 + rate) ** years'),
        ("simple_interest", "principal rate years", 'return principal * rate * years'),
        ("discount", "price p", 'return price * (1 - p / 100)'),
        ("tax", "price rate", 'return price * (1 + rate / 100)'),
        ("profit", "revenue cost", 'return revenue - cost'),
        ("margin", "profit revenue", 'if revenue is 0 {\n  return 0\n}\nreturn profit / revenue * 100'),
        ("loan_payment", "principal rate months", 'if rate is 0 {\n  return principal / months\n}\nset r to rate / 100 / 12\nreturn principal * r * (1 + r) ** months / ((1 + r) ** months - 1)'),
        ("future_value", "present rate years", 'return present * (1 + rate) ** years'),
    ],
}

CATEGORIES["geometry"] = {
    "ar": "الهندسة",
    "en": "Geometry",
    "packages": [
        ("geometry_plane", "الهندسة المستوية", "Plane geometry"),
        ("geometry_circle", "الدوائر", "Circles"),
        ("geometry_triangle", "المثلثات", "Triangles"),
        ("geometry_vector", "المتجهات", "Vectors"),
        ("geometry_angle", "الزوايا", "Angles"),
    ],
    "functions": [
        ("area_rect", "w h", 'return w * h'),
        ("perimeter_rect", "w h", 'return 2 * (w + h)'),
        ("area_circle", "r", 'return pi() * r * r'),
        ("circumference", "r", 'return 2 * pi() * r'),
        ("area_triangle", "b h", 'return b * h / 2'),
        ("distance", "x1 y1 x2 y2", 'return sqrt((x2 - x1) ** 2 + (y2 - y1) ** 2)'),
        ("midpoint", "x1 y1 x2 y2", 'return [(x1 + x2) / 2, (y1 + y2) / 2]'),
        ("slope", "x1 y1 x2 y2", 'if x2 is x1 {\n  return null\n}\nreturn (y2 - y1) / (x2 - x1)'),
        ("hypotenuse", "a b", 'return hypot(a, b)'),
        ("normalize_angle", "a", 'while a > 180 {\n  set a to a - 360\n}\nwhile a < 0 - 180 {\n  set a to a + 360\n}\nreturn a'),
    ],
}

CATEGORIES["matrix"] = {
    "ar": "المصفوفات",
    "en": "Matrices",
    "packages": [
        ("matrix_basic", "أساسيات المصفوفات", "Basic matrices"),
        ("matrix_ops", "عمليات المصفوفات", "Matrix operations"),
        ("matrix_transform", "التحويلات", "Transforms"),
        ("matrix_stats", "إحصاء المصفوفات", "Matrix statistics"),
        ("matrix_sparse", "المصفوفات المتفرقة", "Sparse matrices"),
    ],
    "functions": [
        ("rows", "m", 'return len(m)'),
        ("cols", "m", 'if len(m) is 0 {\n  return 0\n}\nreturn len(m[0])'),
        ("get", "m r c", 'return m[r][c]'),
        ("set", "m r c v", 'set m[r][c] to v\nreturn m'),
        ("transpose", "m", 'set out to []\nfor c from 0 to {p}_cols(m) - 1 {\n  set row to []\n  for r from 0 to {p}_rows(m) - 1 {\n    set row to push(row, m[r][c])\n  }\n  set out to push(out, row)\n}\nreturn out'),
        ("identity", "n", 'set out to []\nfor r from 0 to n - 1 {\n  set row to []\n  for c from 0 to n - 1 {\n    if r is c {\n      set row to push(row, 1)\n    } else {\n      set row to push(row, 0)\n    }\n  }\n  set out to push(out, row)\n}\nreturn out'),
        ("add", "a b", 'set out to []\nfor r from 0 to {p}_rows(a) - 1 {\n  set row to []\n  for c from 0 to {p}_cols(a) - 1 {\n    set row to push(row, a[r][c] + b[r][c])\n  }\n  set out to push(out, row)\n}\nreturn out'),
        ("scale", "m k", 'set out to []\nfor r from 0 to {p}_rows(m) - 1 {\n  set row to []\n  for c from 0 to {p}_cols(m) - 1 {\n    set row to push(row, m[r][c] * k)\n  }\n  set out to push(out, row)\n}\nreturn out'),
        ("dot", "a b", 'set total to 0\nfor i from 0 to len(a) - 1 {\n  set total to total + a[i] * b[i]\n}\nreturn total'),
        ("multiply", "a b", 'set out to []\nfor r from 0 to {p}_rows(a) - 1 {\n  set row to []\n  for c from 0 to {p}_cols(b) - 1 {\n    set total to 0\n    for k from 0 to {p}_cols(a) - 1 {\n      set total to total + a[r][k] * b[k][c]\n    }\n    set row to push(row, total)\n  }\n  set out to push(out, row)\n}\nreturn out'),
    ],
}

CATEGORIES["probability"] = {
    "ar": "الاحتمالات",
    "en": "Probability",
    "packages": [
        ("probability_basic", "أساسيات الاحتمال", "Basic probability"),
        ("probability_dist", "التوزيعات", "Distributions"),
        ("probability_bayes", "قاعدة بايز", "Bayes"),
        ("probability_odds", "الاحتمالات والفرص", "Odds"),
        ("probability_sampling", "العينات", "Sampling"),
    ],
    "functions": [
        ("factorial", "n", 'return factorial(n)'),
        ("permutations", "n r", 'return factorial(n) // factorial(n - r)'),
        ("combinations", "n r", 'return factorial(n) // (factorial(r) * factorial(n - r))'),
        ("binomial", "n k p", 'return {p}_combinations(n, k) * (p ** k) * ((1 - p) ** (n - k))'),
        ("mean", "xs", 'if len(xs) is 0 {\n  return 0\n}\nreturn sum_list(xs) / len(xs)'),
        ("variance", "xs", 'set m to {p}_mean(xs)\nset total to 0\nfor each x in xs {\n  set total to total + (x - m) * (x - m)\n}\nif len(xs) is 0 {\n  return 0\n}\nreturn total / len(xs)'),
        ("uniform", "a b", 'return a + (b - a) * random()'),
        ("normal_pdf", "x mean sd", 'if sd is 0 {\n  return 0\n}\nreturn exp(-0.5 * ((x - mean) / sd) ** 2) / (sd * sqrt(2 * pi()))'),
        ("bayes", "p_a p_b_given_a p_b", 'if p_b is 0 {\n  return 0\n}\nreturn p_a * p_b_given_a / p_b'),
        ("odds", "p", 'if p is 1 {\n  return null\n}\nreturn p / (1 - p)'),
    ],
}

CATEGORIES["io"] = {
    "ar": "الإدخال والإخراج النصي",
    "en": "Text IO",
    "packages": [
        ("io_text", "النصوص", "Text"),
        ("io_lines", "الأسطر", "Lines"),
        ("io_csv", "CSV", "CSV"),
        ("io_tsv", "TSV", "TSV"),
        ("io_format", "التنسيق", "Formatting"),
    ],
    "functions": [
        ("lines", "text", 'return lines(text)'),
        ("words", "text", 'return words(text)'),
        ("split_lines", "text", 'return lines(text)'),
        ("join_lines", "xs", 'return join(xs, "\\n")'),
        ("csv_row", "xs", 'return join(xs, ",")'),
        ("csv_parse", "line", 'return split(line, ",")'),
        ("tsv_row", "xs", 'return join(xs, "\\t")'),
        ("tsv_parse", "line", 'return split(line, "\\t")'),
        ("trim_lines", "xs", 'set out to []\nfor each line in xs {\n  set out to push(out, trim(line))\n}\nreturn out'),
        ("indent", "text n", 'set pad to repeat_text(" ", n)\nset out to []\nfor each line in lines(text) {\n  set out to push(out, pad + line)\n}\nreturn join(out, "\\n")'),
    ],
}

CATEGORIES["crypto"] = {
    "ar": "التشفير البسيط",
    "en": "Simple ciphers",
    "packages": [
        ("crypto_caesar", "شيفرة قيصر", "Caesar"),
        ("crypto_xor", "شيفرة XOR", "XOR"),
        ("crypto_hash", "التجزئة", "Hashing"),
        ("crypto_rot", "ROT13", "ROT13"),
        ("crypto_base36", "الأساس 36", "Base36"),
    ],
    "functions": [
        ("caesar", "text shift", 'set out to ""\nfor each ch in chars(text) {\n  set code to ord(ch)\n  if code >= 65 and code <= 90 {\n    set code to 65 + (code - 65 + shift) % 26\n  } elif code >= 97 and code <= 122 {\n    set code to 97 + (code - 97 + shift) % 26\n  }\n  set out to out + chr(code)\n}\nreturn out'),
        ("caesar_decode", "text shift", 'return {p}_caesar(text, 0 - shift)'),
        ("xor_cipher", "text key", 'set out to ""\nif len(key) is 0 {\n  return text\n}\nfor i from 0 to len(text) - 1 {\n  set code to bit_xor(ord(text[i]), ord(key[i % len(key)]))\n  set out to out + chr(code)\n}\nreturn out'),
        ("xor_decode", "text key", 'return {p}_xor_cipher(text, key)'),
        ("checksum", "text", 'set total to 0\nfor each ch in chars(text) {\n  set total to total + ord(ch)\n}\nreturn total % 256'),
        ("hash_simple", "text", 'set h to 0\nfor each ch in chars(text) {\n  set h to (h * 31 + ord(ch)) % 1000000007\n}\nreturn h'),
        ("rot13", "text", 'return {p}_caesar(text, 13)'),
        ("rot13_decode", "text", 'return {p}_caesar(text, -13)'),
        ("base36", "n", 'set digits to "0123456789abcdefghijklmnopqrstuvwxyz"\nif n is 0 {\n  return "0"\n}\nset out to ""\nwhile n > 0 {\n  set d to n % 36\n  set out to char_at(digits, d) + out\n  set n to n // 36\n}\nreturn out'),
        ("from_base36", "text", 'set digits to "0123456789abcdefghijklmnopqrstuvwxyz"\nset total to 0\nfor each ch in chars(lower(text)) {\n  set total to total * 36 + index_of(digits, ch)\n}\nreturn total'),
    ],
}

CATEGORIES["system"] = {
    "ar": "النظام والمسارات",
    "en": "System and paths",
    "packages": [
        ("system_path", "المسارات", "Paths"),
        ("system_file", "أسماء الملفات", "File names"),
        ("system_env", "البيئة", "Environment"),
        ("system_cli", "سطر الأوامر", "CLI"),
        ("system_log", "السجلات", "Logs"),
    ],
    "functions": [
        ("path_join", "a b", 'if ends_with(a, "/") {\n  return a + b\n}\nreturn a + "/" + b'),
        ("path_split", "p", 'return [{p}_dirname(p), {p}_basename(p)]'),
        ("ext", "p", 'set name to {p}_basename(p)\nset i to index_of(name, ".")\nif i < 0 {\n  return ""\n}\nreturn slice(name, i, len(name))'),
        ("basename", "p", 'set parts to split(p, "/")\nreturn last(parts)'),
        ("dirname", "p", 'set parts to split(p, "/")\nif len(parts) <= 1 {\n  return "."\n}\nreturn join(slice(parts, 0, len(parts) - 1), "/")'),
        ("normalize_path", "p", 'return replace(p, "//", "/")'),
        ("is_abs", "p", 'return starts_with(p, "/")'),
        ("strip_ext", "p", 'set i to index_of(p, ".")\nif i < 0 {\n  return p\n}\nreturn slice(p, 0, i)'),
        ("add_ext", "p e", 'if starts_with(e, ".") {\n  return p + e\n}\nreturn p + "." + e'),
        ("quote", "s", 'return "\\"" + s + "\\""'),
    ],
}

# Purpose-specific additions for packages whose category template is too generic.
EXTRAS = {
    "stats_correlation": [
        ("covariance", "xs ys", 'set n to len(xs)\nif n is 0 {\n  return 0\n}\nset mx to {p}_mean(xs)\nset my to {p}_mean(ys)\nset total to 0\nfor i from 0 to n - 1 {\n  set total to total + (xs[i] - mx) * (ys[i] - my)\n}\nreturn total / n'),
        ("pearson", "xs ys", 'set sx to {p}_stddev(xs)\nset sy to {p}_stddev(ys)\nif sx is 0 or sy is 0 {\n  return 0\n}\nreturn {p}_covariance(xs, ys) / (sx * sy)'),
        ("ranks", "xs", 'set n to len(xs)\nset out to []\nfor i from 0 to n - 1 {\n  set rank to 0\n  for j from 0 to n - 1 {\n    if xs[j] < xs[i] {\n      set rank to rank + 1\n    }\n  }\n  set out to push(out, rank)\n}\nreturn out'),
        ("spearman", "xs ys", 'return {p}_pearson({p}_ranks(xs), {p}_ranks(ys))'),
    ],
    "stats_moving": [
        ("sma", "xs window", 'set out to []\nif window <= 0 or len(xs) < window {\n  return out\n}\nfor i from 0 to len(xs) - window {\n  set total to 0\n  for j from i to i + window - 1 {\n    set total to total + xs[j]\n  }\n  set out to push(out, total / window)\n}\nreturn out'),
        ("ema", "xs alpha", 'set out to []\nif len(xs) is 0 {\n  return out\n}\nset prev to xs[0]\nset out to push(out, prev)\nfor i from 1 to len(xs) - 1 {\n  set prev to alpha * xs[i] + (1 - alpha) * prev\n  set out to push(out, prev)\n}\nreturn out'),
    ],
    "stats_outlier": [
        ("quartiles", "xs", 'set s to sort(xs)\nset n to len(s)\nif n is 0 {\n  return [0, 0, 0]\n}\nreturn [s[n // 4], {p}_median(s), s[(3 * n) // 4]]'),
        ("iqr_bounds", "xs", 'set q to {p}_quartiles(xs)\nset iqr to q[2] - q[0]\nreturn [q[0] - 1.5 * iqr, q[2] + 1.5 * iqr]'),
        ("outliers", "xs", 'set bounds to {p}_iqr_bounds(xs)\nset out to []\nfor each x in xs {\n  if x < bounds[0] or x > bounds[1] {\n    set out to push(out, x)\n  }\n}\nreturn out'),
        ("zscore_outliers", "xs threshold", 'set out to []\nfor each x in xs {\n  if abs({p}_zscore(xs, x)) > threshold {\n    set out to push(out, x)\n  }\n}\nreturn out'),
    ],
    "matrix_stats": [
        ("sum", "m", 'set total to 0\nfor each row in m {\n  for each x in row {\n    set total to total + x\n  }\n}\nreturn total'),
        ("mean", "m", 'set count to {p}_rows(m) * {p}_cols(m)\nif count is 0 {\n  return 0\n}\nreturn {p}_sum(m) / count'),
        ("row_sums", "m", 'set out to []\nfor each row in m {\n  set out to push(out, sum_list(row))\n}\nreturn out'),
        ("col_sums", "m", 'set out to []\nif {p}_cols(m) is 0 {\n  return out\n}\nfor c from 0 to {p}_cols(m) - 1 {\n  set total to 0\n  for r from 0 to {p}_rows(m) - 1 {\n    set total to total + m[r][c]\n  }\n  set out to push(out, total)\n}\nreturn out'),
        ("trace", "m", 'set n to {p}_rows(m)\nif {p}_cols(m) < n {\n  set n to {p}_cols(m)\n}\nset total to 0\nfor i from 0 to n - 1 {\n  set total to total + m[i][i]\n}\nreturn total'),
    ],
    "matrix_transform": [
        ("rotation", "angle", 'set r to rad(angle)\nset c to cos(r)\nset s to sin(r)\nreturn [[c, 0 - s], [s, c]]'),
        ("scaling", "sx sy", 'return [[sx, 0], [0, sy]]'),
        ("translation", "tx ty", 'return [[1, 0, tx], [0, 1, ty], [0, 0, 1]]'),
        ("apply", "m v", 'if {p}_rows(m) is 3 {\n  return {p}_multiply(m, [[v[0]], [v[1]], [1]])\n}\nreturn {p}_multiply(m, [[v[0]], [v[1]]])'),
    ],
    "probability_basic": [
        ("expected", "values probabilities", 'set total to 0\nfor i from 0 to len(values) - 1 {\n  set total to total + values[i] * probabilities[i]\n}\nreturn total'),
    ],
    "probability_dist": [
        ("erf", "x", 'set sign to 1\nif x < 0 {\n  set sign to -1\n  set x to 0 - x\n}\nset t to 1 / (1 + 0.3275911 * x)\nset y to 1 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(0 - x * x)\nreturn sign * y'),
        ("normal_cdf", "x mean sd", 'if sd is 0 {\n  return 0\n}\nreturn 0.5 * (1 + {p}_erf((x - mean) / sd / sqrt(2)))'),
        ("binomial_pmf", "n k p", 'return {p}_combinations(n, k) * (p ** k) * ((1 - p) ** (n - k))'),
        ("binomial_cdf", "n k p", 'set total to 0\nfor i from 0 to k {\n  set total to total + {p}_binomial_pmf(n, i, p)\n}\nreturn total'),
    ],
    "probability_odds": [
        ("from_odds", "o", 'if o < 0 {\n  return 0\n}\nreturn o / (1 + o)'),
        ("log_odds", "p", 'if p <= 0 or p >= 1 {\n  return null\n}\nreturn log(p / (1 - p))'),
    ],
    "probability_sampling": [
        ("shuffle", "xs", 'set out to slice(xs, 0, len(xs))\nif len(out) > 1 {\n  for i from len(out) - 1 to 1 {\n    set j to random_int(0, i)\n    set t to out[i]\n    set out[i] to out[j]\n    set out[j] to t\n  }\n}\nreturn out'),
        ("sample", "xs n", 'set pool to {p}_shuffle(xs)\nif n >= len(pool) {\n  return pool\n}\nreturn slice(pool, 0, n)'),
        ("weighted_choice", "values weights", 'set total to sum_list(weights)\nif total <= 0 {\n  return values[0]\n}\nset r to random() * total\nset acc to 0\nfor i from 0 to len(values) - 1 {\n  set acc to acc + weights[i]\n  if r <= acc {\n    return values[i]\n  }\n}\nreturn values[len(values) - 1]'),
    ],
}

SEEDS = [
    ("mathx", "math", "رياضيات متقدمة", "Advanced math"),
    ("json", "data", "أدوات JSON", "JSON helpers"),
    ("robotics", "hardware", "حركية الروبوتات", "Robotics helpers"),
    ("testkit", "tooling", "أدوات الاختبار", "Testing helpers"),
    ("chart", "graphics", "رسوم بيانية", "Charts and plots"),
    ("ui", "graphics", "عناصر واجهة", "UI widgets"),
]


def render(package, category, functions, version):
    lines = [
        f"# {package} {version} — {category}",
        f"# category: {category}",
        "",
    ]
    for name, params, body in functions:
        body = body.replace("{p}", package)
        lines.append(f"func {package}_{name} {params} {{".replace("  {", " {"))
        lines.extend("  " + line for line in body.splitlines())
        lines.append("}")
        lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def main():
    PACKAGES.mkdir(parents=True, exist_ok=True)
    rows = []
    generated = 0
    functions = 0
    keep = set(EXTRAS) | HAND_WRITTEN
    for category, spec in CATEGORIES.items():
        for index, (package, desc_ar, desc_en) in enumerate(spec["packages"]):
            if index != 0 and package not in keep:
                continue
            version = PACKAGE_VERSIONS.get(package, VERSION)
            if package in HAND_WRITTEN:
                if not (PACKAGES / f"{package}.cortex").exists():
                    raise SystemExit(f"hand-written package missing: {package}")
            else:
                package_functions = spec["functions"] + EXTRAS.get(package, [])
                source = render(package, category, package_functions, version)
                (PACKAGES / f"{package}.cortex").write_text(source)
                generated += 1
                functions += len(package_functions)
            rows.append((package, version, category, desc_ar, desc_en))
    for package, category, desc_ar, desc_en in SEEDS:
        if not (PACKAGES / f"{package}.cortex").exists():
            raise SystemExit(f"seed package missing: {package}")
        rows.append((package, VERSION, category, desc_ar, desc_en))
    rows.sort()
    lines = ["name\tversion\tcategory\tdesc_ar\tdesc_en"]
    lines.extend("\t".join(row) for row in rows)
    CATALOG.write_text("\n".join(lines) + "\n")
    keep_names = {row[0] for row in rows}
    for path in PACKAGES.glob("*.cortex"):
        if path.stem not in keep_names:
            path.unlink()
    print(f"generated {generated} packages / {functions} functions")
    print(f"catalog has {len(rows)} packages")


if __name__ == "__main__":
    main()
