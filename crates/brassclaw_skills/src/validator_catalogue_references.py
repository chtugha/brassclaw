def check_review_catalogue_references(inputs):
    structure = inputs["structure"]
    if structure["rule_id"] != "catalogue_structure":
        raise ValueError("actual catalogue structure result required")
    if not structure["ok"]:
        return {"rule_id": "catalogue_workflow_references", "ok": False,
                "errors": ["catalogue references: valid original catalogue structure required"]}
    subject, entries = _validator_review_subject(inputs)
    candidate = subject["candidate"]
    if candidate["reference"]["class_code"] != 23:
        raise ValueError("ExtensionCatalogue subject required")
    document = candidate["revision"]["document"]
    # The prior structure rule checks actual UUID/group shapes; the native
    # observer binds both rules to this same complete immutable original.
    context = {entry["reference"]["uuid"].lower(): entry for entry in entries[1:]}
    dependencies = set(value.lower() for value in candidate["revision"]["dependencies"])
    errors = []
    names = {}
    for child in document["child_component_ids"]:
        identity = child.lower()
        if identity not in dependencies:
            errors.append("catalogue.child_component_ids: direct member is not a declared retained dependency")
        if identity not in context:
            errors.append("catalogue.child_component_ids: original child context missing")
            continue
        entry = context[identity]
        name = entry["revision"]["document"].get("name")
        if type(name) is str:
            if name not in names:
                names[name] = 0
            if entry["reference"]["class_code"] == 21:
                names[name] += 1
    for group in document["task_groups"]:
        for name in group.get("recipe_ids", []):
            # Existing recipe_ids contain names, not UUIDs. Never resolve a
            # matching command, current row, transitive-only or unrelated entry.
            recipes = names.get(name, 0)
            if recipes == 0:
                if name in names:
                    errors.append("catalogue.task_groups: referenced name is not a Recipe child: " + name)
                else:
                    errors.append("catalogue.task_groups: referenced Recipe name is missing from the original child inventory: " + name)
            elif recipes != 1:
                errors.append("catalogue.task_groups: referenced Recipe name is ambiguous in the original child inventory: " + name)
    # Neither inventory membership nor a successful reference check approves
    # child components, executes their workflows or registers matching intents.
    return {"rule_id": "catalogue_workflow_references", "ok": not errors, "errors": errors}
