def _pure_behavior_data(value):
    # Monty's JSON parser accepts non-finite floats and arbitrary integers.
    # Native typed Values do not. These are representation bounds, not a new
    # configurable resource quota or an interpretation of candidate contracts.
    pending = [value]
    while pending:
        item = pending.pop()
        if type(item) is float:
            if item != item or abs(item) == float("inf"):
                raise ValueError("finite native JSON numbers required")
        elif type(item) is int:
            if item < -9223372036854775808 or item > 18446744073709551615:
                raise ValueError("native JSON integer representation required")
        elif type(item) is dict:
            if any(type(key) is not str for key in item):
                raise ValueError("native JSON object keys required")
            pending.extend(item.values())
        elif type(item) is list:
            pending.extend(item)
        elif item is not None and type(item) is not bool and type(item) is not str:
            raise ValueError("native JSON data required")


def _pure_behavior_equal(left, right):
    # Typed JSON equality: Python otherwise equates True, 1 and 1.0, including
    # when nested in containers. Dictionary order is not data semantics.
    pending = [(left, right)]
    while pending:
        first, second = pending.pop()
        if type(first) is not type(second):
            return False
        if type(first) is dict:
            if set(first) != set(second):
                return False
            pending.extend((first[key], second[key]) for key in first)
        elif type(first) is list:
            if len(first) != len(second):
                return False
            pending.extend(zip(first, second))
        # The retained native fingerprint preserves the JSON representation of
        # signed zero. Same-type numeric equality alone would erase that fact.
        elif first != second or (type(first) is float and str(first) != str(second)):
            return False
    return True


def _pure_behavior_outcome(value, expected):
    if type(value) is not dict:
        raise ValueError("complete Pure outcome required")
    kind = value.get("kind")
    if kind == "return" or (kind == "result_contract_violation" and not expected):
        if set(value) != {"kind", "value"}:
            raise ValueError("complete Pure value outcome required")
    elif kind == "python_exception":
        if set(value) != {"kind", "exception"}:
            raise ValueError("complete Pure exception outcome required")
        exception = value["exception"]
        if type(exception) is not dict or set(exception) != {"format", "class", "message"}:
            raise ValueError("complete native Python exception required")
        if exception["format"] != "native-python-exception/1" or type(exception["class"]) is not str or not exception["class"] or type(exception["message"]) is not str:
            raise ValueError("complete native Python exception required")
        if exception["class"] in ["MemoryError", "TimeoutError", "RecursionError"]:
            raise ValueError("resource-origin exception is not behavior evidence")
    else:
        raise ValueError("supported Pure outcome required")


def compare_review_pure_behavior(inputs):
    import json
    subject, entries = _validator_review_subject(inputs)
    if subject["format"] not in ["component-validator-subject/1", "installation-validator-subject/1"] or subject["candidate"]["reference"]["class_code"] != 22:
        raise ValueError("standalone PythonCode subject required")
    candidate = subject["candidate"]
    document = candidate["revision"]["document"]
    preload = document.get("preload")
    if type(preload) is not dict or type(preload.get("exports")) is not dict or not preload["exports"]:
        raise ValueError("nonempty original public export inventory required")
    plan = json.loads(inputs["plan_json"])
    observations = json.loads(inputs["observations_json"])
    _pure_behavior_data(plan)
    _pure_behavior_data(observations)
    if type(plan) is not dict or set(plan) != {"format", "subject_checksum", "candidate", "exports"} or plan["format"] != "pure-behavior-plan/1":
        raise ValueError("complete Pure behavior plan required")
    if plan["subject_checksum"] != subject["subject_checksum"] or not _pure_behavior_equal(plan["candidate"], candidate["reference"]):
        raise ValueError("behavior plan differs from original subject")
    if type(plan["exports"]) is not dict or set(plan["exports"]) != set(preload["exports"]):
        raise ValueError("behavior plan must cover every original public export")
    if type(observations) is not dict or set(observations) != {"format", "subject_checksum", "candidate", "cases"} or observations["format"] != "pure-behavior-observations/1":
        raise ValueError("complete Pure behavior observations required")
    if observations["subject_checksum"] != subject["subject_checksum"] or not _pure_behavior_equal(observations["candidate"], candidate["reference"]):
        raise ValueError("behavior observations differ from original subject")
    if type(observations["cases"]) is not list:
        raise ValueError("complete Pure case observations required")
    planned = {}
    for export, cases in plan["exports"].items():
        if type(cases) is not list or not cases:
            raise ValueError("nonempty cases required for every public export")
        for case in cases:
            if type(case) is not dict or set(case) != {"case_id", "inputs", "expected"}:
                raise ValueError("complete planned Pure case required")
            identity = case["case_id"]
            if type(identity) is not str or not identity or identity in planned or type(case["inputs"]) is not dict:
                raise ValueError("distinct planned Pure case identities and typed inputs required")
            _pure_behavior_outcome(case["expected"], True)
            planned[identity] = (export, case)
    actual = {}
    for case in observations["cases"]:
        if type(case) is not dict or set(case) != {"case_id", "export", "inputs", "outcome"}:
            raise ValueError("complete observed Pure case required")
        identity = case["case_id"]
        if type(identity) is not str or not identity or identity in actual or identity not in planned:
            raise ValueError("distinct original planned observations required")
        if type(case["export"]) is not str or type(case["inputs"]) is not dict:
            raise ValueError("original observed export and typed inputs required")
        _pure_behavior_outcome(case["outcome"], False)
        actual[identity] = case
    if set(actual) != set(planned):
        raise ValueError("every planned Pure case observation required")
    errors = []
    for identity, pair in planned.items():
        export, case = pair
        observed = actual[identity]
        prefix = "case " + identity + ": "
        if observed["export"] != export:
            errors.append(prefix + "original export differs")
        if not _pure_behavior_equal(observed["inputs"], case["inputs"]):
            errors.append(prefix + "original inputs differ")
        if observed["outcome"]["kind"] == "result_contract_violation":
            errors.append(prefix + "candidate result violates its original contract")
        elif not _pure_behavior_equal(observed["outcome"], case["expected"]):
            errors.append(prefix + "actual outcome differs from the review expectation")
    # This function compares supplied data only. The caller must authenticate
    # original settlements and independently review the plan's meaningfulness.
    return {"rule_id": "python_pure_behavior_comparison", "ok": not errors, "errors": errors}
