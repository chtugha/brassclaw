# Review data only. The retained owner authenticates originals; exact-view
# human review still owns semantic adequacy and not-applicable rationales.
def check_review_pure_plan(inputs):
    import json
    subject, entries = _validator_review_subject(inputs)
    if subject['format'] != 'component-validator-subject/1' or subject['candidate']['reference']['class_code'] != 22:
        raise ValueError('standalone authored PythonCode subject required')
    original = json.loads(inputs['original_plan_json'])
    projected = json.loads(inputs['plan_json'])
    _pure_behavior_data(original)
    _pure_behavior_data(projected)
    if type(original) is not dict or set(original) != {'format', 'request', 'reviewer', 'source_view_bytes', 'preparation_bytes', 'preparation_checksum', 'cases'} or original['format'] != 'original-pure-behavior-plan/1':
        raise ValueError('complete original operator plan required')
    request = original['request']
    if type(request) is not dict or set(request) != {'plan_id', 'submission_id', 'source_view_checksum', 'exports'} or request['submission_id'] != subject['submission_id']:
        raise ValueError('original plan subject differs')
    source = json.loads(original['source_view_bytes'])
    if type(source) is not dict or source.get('format') != 'pure-behavior-source-view/1' or not _pure_behavior_equal(source.get('subject'), subject):
        raise ValueError('original plan Source view differs')
    if type(projected) is not dict or set(projected) != {'format', 'subject_checksum', 'candidate', 'exports'} or projected['format'] != 'pure-behavior-plan/1' or projected['subject_checksum'] != subject['subject_checksum'] or not _pure_behavior_equal(projected['candidate'], subject['candidate']['reference']):
        raise ValueError('projected comparison plan differs')
    public = subject['candidate']['revision']['document']['preload']['exports']
    if type(public) is not dict or not public or type(request['exports']) is not dict or type(original['cases']) is not list:
        raise ValueError('original public export and case inventory required')
    native = {}
    identities = set()
    for case in original['cases']:
        if type(case) is not dict or set(case) != {'id', 'export', 'ordinal', 'inputs', 'bound_inputs'} or type(case['id']) is not str or not case['id'] or case['id'] in identities or type(case['export']) is not str or type(case['ordinal']) is not int or case['ordinal'] < 0:
            raise ValueError('distinct native original cases required')
        pair = (case['export'], case['ordinal'])
        if pair in native or (case['bound_inputs'] is not None and (type(case['bound_inputs']) is not dict or type(case['inputs']) is not dict)):
            raise ValueError('distinct native input-binding observations required')
        native[pair] = case
        identities.add(case['id'])
    errors = []
    if set(request['exports']) != set(public):
        errors.append('review plan must cover every original public export')
    allowed = {'valid', 'invalid', 'boundary', 'invalid_not_applicable', 'boundary_not_applicable'}
    rebuilt = {}
    count = 0
    for export, cases in request['exports'].items():
        if export not in public or type(cases) is not list:
            raise ValueError('declared original export cases required')
        categories = set()
        accepted = False
        boundaries = False
        for ordinal, entry in enumerate(cases):
            pair = (export, ordinal)
            if pair not in native or type(entry) is not dict or set(entry) != {'inputs', 'expected', 'categories', 'explanation'}:
                raise ValueError('original request and native case inventory differ')
            count += 1
            case = native[pair]
            if not _pure_behavior_equal(entry['inputs'], case['inputs']):
                raise ValueError('original requested inputs differ from native binding')
            tags = entry['categories']
            if type(tags) is not list or any(type(tag) is not str for tag in tags):
                raise ValueError('explicit case categories required')
            if not tags or len(tags) != len(set(tags)) or any(tag not in allowed for tag in tags):
                errors.append('export ' + export + ': distinct supported case categories required')
            if type(entry['explanation']) is not str or not entry['explanation'].strip():
                errors.append('export ' + export + ': independent case rationale required')
            tags = set(tags)
            if ('invalid' in tags and 'invalid_not_applicable' in tags) or ('boundary' in tags and 'boundary_not_applicable' in tags):
                errors.append('export ' + export + ': category and not-applicable explanation conflict')
            if case['bound_inputs'] is None:
                if not _pure_behavior_equal(entry['expected'], {'kind': 'input_rejection'}) or tags != {'invalid'}:
                    errors.append('export ' + export + ': native binding refusal must be expected explicitly as an invalid input')
                else:
                    categories.add('invalid')
                continue
            try:
                _pure_behavior_outcome(entry['expected'], True)
            except ValueError:
                errors.append('export ' + export + ': supported expected outcome required')
            if 'valid' in tags:
                accepted = True
            if 'boundary' in tags:
                boundaries = True
            categories.update(tags)
            rebuilt.setdefault(export, []).append({'case_id': case['id'], 'inputs': case['inputs'], 'expected': entry['expected']})
        if ('invalid' in categories and 'invalid_not_applicable' in categories) or ('boundary' in categories and 'boundary_not_applicable' in categories):
            errors.append('export ' + export + ': coverage conflicts with its not-applicable rationale')
        if not accepted:
            errors.append('export ' + export + ': a genuinely accepted valid invocation is required')
        if 'invalid' not in categories and 'invalid_not_applicable' not in categories:
            errors.append('export ' + export + ': invalid-input coverage or explicit reviewed rationale is required')
        if not boundaries and 'boundary_not_applicable' not in categories:
            errors.append('export ' + export + ': accepted boundary coverage or explicit reviewed rationale is required')
    if count != len(native) or not _pure_behavior_equal(rebuilt, projected['exports']):
        raise ValueError('complete projected accepted-case plan required')
    # These are necessary review-data checks. Meaningful case selection and each
    # not-applicable rationale still require the exact-view semantic human review.
    return {'rule_id': 'python_pure_behavior_plan', 'ok': not errors, 'errors': errors}
