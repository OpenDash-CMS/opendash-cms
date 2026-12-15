import { useLayoutEffect, useRef, useState } from 'react';
import type { FieldSpec } from './types.ts';
import { errorSnapshot } from './fieldErrors.ts';

type Values = Record<string, unknown>;
type Errors = Record<string, string>;
type Result = { resolve: ReturnType<typeof errorSnapshot>; errors: Errors };

// Each submit owns its snapshot. A later submit or a change of document invalidates its callback.
export function useFieldValidation(scope: string, values: Values) {
  const serial = useRef(0);
  const [result, setResult] = useState<Result | null>(null);
  useLayoutEffect(() => {
    setResult(null);
    return () => { serial.current++; };
  }, [scope]);

  function begin(fields: readonly FieldSpec[], submitted: Values = values) {
    const request = ++serial.current;
    setResult(null);
    const resolve = errorSnapshot(fields, submitted);
    return (errors?: Errors) => {
      if (request === serial.current && errors && Object.keys(errors).length) setResult({ resolve, errors });
    };
  }

  function reset() {
    serial.current++;
    setResult(null);
  }

  const { messages, form } = result?.resolve(result.errors, values) ?? { messages: {}, form: [] };
  return { begin, reset, messages, form };
}
