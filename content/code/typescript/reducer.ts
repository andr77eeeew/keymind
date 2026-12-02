type Action = { type: "add"; text: string } | { type: "clear" };

export function reduce(todos: Todo[], action: Action): Todo[] {
  switch (action.type) {
    case "add":
      return [...todos, { text: action.text, done: false }];
    case "clear":
      return todos.filter((todo) => !todo.done);
  }
}
